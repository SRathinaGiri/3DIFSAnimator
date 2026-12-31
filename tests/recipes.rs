//! Every recipe that comes with the program still works.

use ifs_animator::project::Project;
use ifs_animator::recipe;

#[test]
fn recipes_survive_saving_and_opening() {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("recipes");
    let mut seen = 0;
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let cooked = recipe::cook(&std::fs::read_to_string(&path).unwrap()).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(cooked.warnings.is_empty(), "{name}: {:?}", cooked.warnings);
        let saved = cooked.project.to_json();
        let opened = Project::from_json(&saved).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(opened, cooked.project, "{name}");
        assert_eq!(opened.to_json(), saved, "{name}");
        seen += 1;
    }
    assert!(seen >= 19, "only {seen} recipes found");
}
