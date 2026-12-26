use super::*;
use crate::snapshot::tests::Repository;

fn production(lines: usize) -> Size {
    Size { production: lines, files: 1, ..Size::default() }
}

#[test]
fn options_come_in_any_order_and_default_to_what_is_staged() {
    let staged = Request {
        snapshot: Snapshot::Staged,
        subject: None,
        reason: None,
        mechanical: false,
    };
    assert_eq!(Request::parse(&[]).as_ref(), Some(&staged));
    assert_eq!(Request::parse(&["--staged"]), Some(staged));
    assert_eq!(
        Request::parse(&["--reason", "one table", "--commit", "main"]),
        Some(Request {
            snapshot: Snapshot::Revision("main".to_owned()),
            subject: None,
            reason: Some("one table".to_owned()),
            mechanical: false,
        })
    );
}

#[test]
fn options_that_make_no_sense_are_refused() {
    for arguments in [
        &["--stagd"][..],
        &["--commit"],
        &["--reason", " "],
        &["--staged", "--commit", "main"],
        &["--mechanical", "--mechanical"],
        &["--commit", "main", "--subject", "docs: Add a page"],
    ] {
        assert_eq!(Request::parse(arguments), None, "{arguments:?}");
    }
}

#[test]
fn lines_count_by_what_their_file_is_for() {
    let numstat = "3\t1\tcrates/a/src/lib.rs\0\
                   10\t0\tcrates/a/src/lib/tests.rs\0\
                   20\t0\tcrates/a/tests/support/room.rs\0\
                   40\t0\tcrates/a/src/testdata/menu.txt\0\
                   5\t2\tCHANGELOG.md\0\
                   -\t-\tpublic/assets/logo.png\0\
                   1\t1\t\0docs/old.md\0src/new.rs\0";
    assert_eq!(
        Size::from_numstat(numstat),
        Ok(Size { production: 6, tests: 70, documentation: 7, files: 6 })
    );
    assert!(Size::from_numstat("three\t1\ta.rs\0").is_err());
    assert!(Size::from_numstat("1\t1\t\0only-one-path\0").is_err());
}

#[test]
fn many_production_lines_need_a_reason_and_too_many_have_none() {
    assert!(production(300).problems(false).is_empty());
    assert_eq!(production(301).problems(false).len(), 1);
    assert!(production(800).problems(true).is_empty());
    assert_eq!(production(801).problems(true).len(), 1);
    assert_eq!(production(801).problems(false).len(), 1);
}

#[test]
fn tests_files_and_the_total_have_limits_of_their_own() {
    let at_most =
        Size { production: 300, tests: 800, documentation: 100, files: 15 };
    assert!(at_most.problems(false).is_empty());

    let over =
        Size { production: 300, tests: 801, documentation: 100, files: 16 };
    assert_eq!(
        over.problems(false),
        [
            "801 test lines, but at most 800 are allowed",
            "1201 lines in total, but at most 1200 are allowed",
            "16 files besides documentation, but at most 15 are allowed",
        ]
    );
}

#[test]
fn a_subject_has_a_prefix_or_is_a_version() {
    let longest = format!("docs: {}", "ő".repeat(66));
    for good in ["render/walls: Draw them", "v0.12.0", &longest] {
        assert_eq!(subject_problem(good), None, "{good}");
    }
    let too_long = format!("{longest}s");
    for bad in [
        "Draw walls",
        "small doc updates: more",
        "render:",
        ": Draw walls",
        "v0.12",
        "v0.12.0 and more",
        &too_long,
    ] {
        assert!(subject_problem(bad).is_some(), "{bad}");
    }
}

#[test]
fn staged_changes_and_commits_are_measured_alike() {
    let Some(repository) = Repository::new("size") else { return };
    let root = repository.folder();
    let measured = |arguments: &[&str]| {
        measure(root, &Request::parse(arguments).unwrap()).unwrap()
    };
    let commit = |subject| {
        let user = ["-c", "user.name=Test", "-c", "user.email=test@localhost"];
        let commit = ["-c", "commit.gpgsign=false", "commit", "-qm", subject];
        git(root, None, &[&user[..], &commit].concat()).unwrap();
    };

    repository.write("old.txt", "one\ntwo\nthree\nfour\n");
    repository.stage_all();
    let first = Size { production: 4, files: 1, ..Size::default() };
    assert_eq!(measured(&["--staged"]), (first, None));
    commit("test: Add a file");
    let (first, subject) = measured(&["--commit", "HEAD"]);
    assert_eq!(first.production, 4);
    assert_eq!(subject.as_deref(), Some("test: Add a file"));

    // Moving a file with one line added counts that line.
    git(root, None, &["mv", "old.txt", "new.txt"]).unwrap();
    repository.write("new.txt", "one\ntwo\nthree\nfour\nfive\n");
    repository.stage_all();
    assert_eq!(measured(&[]).0, production(1));
    commit("test: Move the file");
    assert_eq!(measured(&["--commit", "HEAD"]).0, production(1));
}
