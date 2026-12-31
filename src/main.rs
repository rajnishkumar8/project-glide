use project_glide::{Action, Engine, Mode};
fn main() {
    let engine = Engine::default();
    let session = engine.begin(Mode::Guide);
    println!("Project Glide — foundation prototype (dry-run)");
    println!("Annotate: {:?}", engine.validate(session, &Action::Annotate("Hello".into())));
    engine.stop();
    println!("After stop: {:?}", engine.validate(session, &Action::ObserveScreen));
}
