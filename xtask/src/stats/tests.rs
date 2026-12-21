use super::{count_lines, is_test_file};
use std::path::Path;

/// Production and test code lines of a file with both.
fn code_and_tests(source: &str) -> (usize, usize) {
    let counts = count_lines(source, false);
    (counts.code, counts.tests)
}

#[test]
fn line_counter_keeps_inline_comments_with_code() {
    let counts = count_lines("\n// note\nlet value = 1; // note\n", false);

    assert_eq!(counts.files, 1);
    assert_eq!(counts.lines, 3);
    assert_eq!(counts.blank, 1);
    assert_eq!(counts.line_comments, 1);
    assert_eq!(counts.code, 1);
    assert_eq!(counts.tests, 0);
}

#[test]
fn an_inline_test_module_counts_as_tests_to_its_closing_brace() {
    let source = "fn a() {}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    \
                  fn b() {\n        a();\n    }\n}\nfn c() {}\n";

    assert_eq!(code_and_tests(source), (2, 7));
}

#[test]
fn a_test_module_in_its_own_file_leaves_two_test_lines() {
    let source = "#[cfg(test)]\nmod tests;\nfn a() {}\n";

    assert_eq!(code_and_tests(source), (1, 2));
}

#[test]
fn a_test_method_ends_at_its_own_indentation() {
    let source = "impl A {\n    #[cfg(test)]\n    #[must_use]\n    fn b(\n        \
                  &self,\n    ) -> u8 {\n        0\n    }\n\n    fn c() {}\n}\n";

    assert_eq!(code_and_tests(source), (3, 7));
}

#[test]
fn a_test_field_and_a_condition_with_more_parts_count_as_tests() {
    let source = "struct A {\n    #[cfg(test)]\n    b: u8,\n    c: u8,\n}\n\
                  #[cfg(all(test, not(target_arch = \"wasm32\")))]\nmod tests;\n";

    assert_eq!(code_and_tests(source), (3, 4));
}

#[test]
fn test_files_are_named_tests_or_lie_in_a_tests_folder() {
    assert!(is_test_file(Path::new("src/door/tests.rs")));
    assert!(is_test_file(Path::new("src/tests/support.rs")));
    assert!(!is_test_file(Path::new("src/door.rs")));
    assert_eq!(count_lines("fn a() {}\n", true).tests, 1);
}
