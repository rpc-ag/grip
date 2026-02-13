use grip::domain::id::SessionId;
use grip::domain::session::Session;

fn main() {
    let id = SessionId::try_from(11_u64).expect("id should be valid");
    let active = Session::new(id).activate();
    let _invalid = active.activate();
}
