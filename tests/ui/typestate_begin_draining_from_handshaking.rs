use grip::domain::id::SessionId;
use grip::domain::session::Session;

fn main() {
    let id = SessionId::try_from(7_u64).expect("id should be valid");
    let handshaking = Session::new(id);
    let _invalid = handshaking.begin_draining();
}
