use nexterra_core::{save::{load, save}, world::World};
#[test]
fn a_loaded_world_continues_exactly() {
    let p = std::env::temp_dir().join("nexterra_t7.txt");
    let mut a = World::new(7);
    for _ in 0..1000 { a.step(); }
    save(&a, &p).unwrap();
    let mut b = load(&p).unwrap();
    assert_eq!(a, b);
    for _ in 0..1000 { a.step(); b.step(); }
    assert_eq!(a.hash(), b.hash());
}
#[test]
fn broken_files_give_an_error_not_a_crash() {
    let p = std::env::temp_dir().join("nexterra_t7_bad.txt");
    for text in ["", "hello", "nexterra 1\n1 2", "nexterra 1\n1 2 x\n"] {
        std::fs::write(&p, text).unwrap();
        assert!(load(&p).is_err());
    }
    assert!(load(std::path::Path::new("/does/not/exist")).is_err());
}
