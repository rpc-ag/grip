use grip::error::RuntimeError;
use grip::runtime::actor_graph::{ActorGraphSupervisor, ActorMailboxCapacities, WorkerKind};
use miette::Diagnostic;
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};
use tokio::sync::{mpsc, Semaphore, SemaphorePermit};

struct CountingAllocator;

static LIVE_ALLOCATED_BYTES: AtomicUsize = AtomicUsize::new(0);
static SERIAL_TEST_LOCK: Semaphore = Semaphore::const_new(1);

#[global_allocator]
static GLOBAL_ALLOCATOR: CountingAllocator = CountingAllocator;

unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc(layout) };
        if !ptr.is_null() {
            note_allocation(layout.size());
        }
        ptr
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc_zeroed(layout) };
        if !ptr.is_null() {
            note_allocation(layout.size());
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) };
        note_deallocation(layout.size());
    }

    unsafe fn realloc(&self, ptr: *mut u8, old_layout: Layout, new_size: usize) -> *mut u8 {
        let new_ptr = unsafe { System.realloc(ptr, old_layout, new_size) };
        if !new_ptr.is_null() {
            match new_size.cmp(&old_layout.size()) {
                std::cmp::Ordering::Greater => note_allocation(new_size - old_layout.size()),
                std::cmp::Ordering::Less => note_deallocation(old_layout.size() - new_size),
                std::cmp::Ordering::Equal => {}
            }
        }
        new_ptr
    }
}

fn note_allocation(bytes: usize) {
    if bytes == 0 {
        return;
    }
    LIVE_ALLOCATED_BYTES.fetch_add(bytes, Ordering::Relaxed);
}

fn note_deallocation(bytes: usize) {
    if bytes == 0 {
        return;
    }
    let _ = LIVE_ALLOCATED_BYTES.fetch_update(Ordering::Relaxed, Ordering::Relaxed, |current| {
        Some(current.saturating_sub(bytes))
    });
}

fn live_allocated_bytes() -> usize {
    LIVE_ALLOCATED_BYTES.load(Ordering::Relaxed)
}

async fn test_lock() -> SemaphorePermit<'static> {
    SERIAL_TEST_LOCK
        .acquire()
        .await
        .expect("serial actor overflow test lock should be available")
}

fn fixed_capacity_config(capacity: usize) -> ActorMailboxCapacities {
    ActorMailboxCapacities {
        conn_supervisor: capacity,
        stream_registry: capacity,
        persistence_worker: capacity,
        introspection_worker: capacity,
    }
}

fn assert_mailbox_overflow(
    err: &RuntimeError,
    expected_actor: WorkerKind,
    expected_capacity: usize,
) {
    match err {
        RuntimeError::MailboxOverflow { actor, capacity } => {
            assert_eq!(*actor, expected_actor);
            assert_eq!(*capacity, expected_capacity);
        }
        other => panic!("expected mailbox overflow, got {other:?}"),
    }

    let code = Diagnostic::code(err)
        .expect("overflow should expose diagnostic code")
        .to_string();
    assert_eq!(code, expected_actor.overload_error_code());
}

#[tokio::test(flavor = "current_thread")]
async fn actor_mailbox_overflow_maps_to_deterministic_error_code_per_actor() {
    let _guard = test_lock().await;
    let (event_tx, _event_rx) = mpsc::unbounded_channel();
    let supervisor =
        ActorGraphSupervisor::start_with_capacities(event_tx, fixed_capacity_config(1))
            .await
            .expect("startup should succeed");

    for kind in WorkerKind::STARTUP_ORDER {
        supervisor
            .try_send_control(kind)
            .expect("first control message should fit into mailbox");

        let err = supervisor
            .try_send_control(kind)
            .expect_err("second control message should overflow mailbox");
        assert_mailbox_overflow(&err, kind, 1);
    }

    supervisor
        .shutdown()
        .await
        .expect("shutdown should remain graceful after overload");
}

#[tokio::test(flavor = "current_thread")]
async fn overflow_harness_fills_inboxes_to_capacity_with_stable_memory() {
    let _guard = test_lock().await;
    const CAPACITY: usize = 8;
    const OVERFLOW_ATTEMPTS: usize = 12_000;
    const MAX_ALLOWED_DRIFT_BYTES: usize = 16 * 1024;

    let (event_tx, _event_rx) = mpsc::unbounded_channel();
    let supervisor =
        ActorGraphSupervisor::start_with_capacities(event_tx, fixed_capacity_config(CAPACITY))
            .await
            .expect("startup should succeed");

    for kind in WorkerKind::STARTUP_ORDER {
        for _ in 0..CAPACITY {
            supervisor
                .try_send_control(kind)
                .expect("mailbox should accept messages until it reaches capacity");
        }

        let overflow = supervisor
            .try_send_control(kind)
            .expect_err("mailbox should reject the first send past capacity");
        assert_mailbox_overflow(&overflow, kind, CAPACITY);
    }

    let baseline_live_bytes = live_allocated_bytes();
    for _ in 0..OVERFLOW_ATTEMPTS {
        for kind in WorkerKind::STARTUP_ORDER {
            let overflow = supervisor
                .try_send_control(kind)
                .expect_err("full mailbox should keep returning explicit overflow errors");
            assert_mailbox_overflow(&overflow, kind, CAPACITY);
        }
    }

    let live_drift_bytes = live_allocated_bytes().saturating_sub(baseline_live_bytes);
    assert!(
        live_drift_bytes <= MAX_ALLOWED_DRIFT_BYTES,
        "overflow harness showed allocation drift of {live_drift_bytes} bytes; expected <= {MAX_ALLOWED_DRIFT_BYTES}"
    );

    supervisor
        .shutdown()
        .await
        .expect("shutdown should remain graceful after repeated overflow attempts");
}
