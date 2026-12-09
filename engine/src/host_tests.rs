use super::*;
use std::cell::{Cell, RefCell};

#[test]
fn github_groups_feedback_rejects_stale_review_and_reuses_receipt() {
    let dir = env::temp_dir().join(unique());
    fs::create_dir(&dir).unwrap();
    let data: Value =
        serde_json::from_str(include_str!("../../tests/fixtures/github.json")).unwrap();
    let p = json!({"url":"https://github.com/example/demo/pull/7","operation":"one","token":"test-access","remoteBase":"abc1234","key":"def1234","verdict":"COMMENT","body":"Summary","comments":[{"path":"lib.rs","side":"RIGHT","line":4,"body":"Simplify this"}]});
    let writes = Cell::new(0);
    let mut h = Host::new(&p).unwrap();
    h.fixture = Some(Box::new(|req| {
        let path = req.url().path();
        if req.method() == "POST" {
            let body: Value =
                serde_json::from_slice(req.body().unwrap().as_bytes().unwrap()).unwrap();
            assert_eq!(path, "/repos/example/demo/pulls/7/reviews");
            assert_eq!(body["comments"], p["comments"]);
            writes.set(writes.get() + 1);
            return Ok(json!({"id":14}));
        }
        Ok(data[path].clone())
    }));
    assert_eq!(h.discussions(&h.info().unwrap()).unwrap()[0]["line"], 4);
    let mut stale = p.clone();
    stale["key"] = json!("older");
    assert!(handle(&h, "publish", &stale, &dir).is_err());
    assert_eq!(writes.get(), 0);
    for _ in 0..2 {
        assert_eq!(handle(&h, "publish", &p, &dir).unwrap()["id"], 14)
    }
    assert_eq!(writes.get(), 1);
    fs::remove_dir_all(dir).unwrap();
}
#[test]
fn github_sign_in_is_required_for_private_reads_and_remote_writes() {
    let p = json!({"url":"https://github.com/example/demo/pull/7","operation":"test"});
    let dir = env::temp_dir().join(unique());
    fs::create_dir(&dir).unwrap();
    let mut h = Host::new(&p).unwrap();
    h.fixture = Some(Box::new(|_| panic!("write attempted before sign-in")));
    for m in [
        "publish",
        "companion",
        "githubDraftStart",
        "githubDraft",
        "githubDraftStatus",
    ] {
        assert_eq!(handle(&h, m, &p, &dir).unwrap_err(), GITHUB_AUTH_REQUIRED);
    }
    assert!(handle(&h, "githubDraftProgress", &p, &dir)
        .unwrap()
        .is_null());
    h.fixture = Some(Box::new(|_| Err("Host returned 404 Not Found".into())));
    for token in ["", "test-access"] {
        h.token = Cow::Borrowed(token);
        let error = crate::rpc_error(&h.info().unwrap_err());
        assert_eq!(error["code"], -32002);
        assert_eq!(error["data"]["reason"], "pullRequestNotFound");
    }
    // A rejected write can be retried with the same operation ID.
    assert_eq!(
        once(&dir, "write", || Err(GITHUB_AUTH_REQUIRED.into())).unwrap_err(),
        GITHUB_AUTH_REQUIRED
    );
    assert_eq!(once(&dir, "write", || Ok(json!(42))).unwrap(), 42);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn moz_phab_login_is_scoped_to_the_exact_api_origin_and_read_operations() {
    let home = env::temp_dir().join(unique());
    fs::create_dir(&home).unwrap();
    fs::write(
        home.join(".arcrc"),
        json!({"hosts":{
            "https://source.example/api/":{"token":"local-read-token"},
            "https://github.com/api/":{"token":"other-token"}
        }})
        .to_string(),
    )
    .unwrap();
    let url = "https://source.example/D7";
    for (method, target, supplied, expected) in [
        ("import", url, "", "local-read-token"),
        ("hostInfo", url, "", "local-read-token"),
        ("import", url, "explicit", "explicit"),
        ("import", "https://sub.source.example/D7", "", ""),
        ("import", "https://source.example:1234/D7", "", ""),
        ("import", "https://github.com/example/demo/pull/7", "", ""),
        ("publish", url, "", ""),
        ("companion", url, "", ""),
    ] {
        let params = json!({"url":target,"token":supplied});
        let mut host = Host::new(&params).unwrap();
        host.use_moz_phab_login(method, &home);
        assert_eq!(host.token.as_ref(), expected);
    }
    fs::remove_dir_all(home).unwrap();
}

#[test]
fn conduit_recognizes_auth_challenges_without_exposing_rejected_tokens() {
    let p = json!({"url":"https://source.example/D7"});
    for code in ["ERR-INVALID-SESSION", "ERR-INVALID-AUTH", "ERR-PERMISSIONS"] {
        let mut h = Host::new(&p).unwrap();
        h.fixture = Some(Box::new(|_| {
            let detail = if code == "ERR-PERMISSIONS" {
                "Revision is private"
            } else {
                "Rejected token: test-secret"
            };
            Ok(json!({"error_code":code,"error_info":detail}))
        }));
        let message = h.info().unwrap_err();
        if code == "ERR-PERMISSIONS" {
            assert!(message.contains("Revision is private"));
        } else {
            assert_eq!(message, AUTH_REQUIRED);
        }
    }
}

#[test]
fn differential_url_import_applies_the_active_patch_and_reads_discussion() {
    let dir = env::temp_dir().join(unique());
    let repo = dir.join("checkout");
    fs::create_dir_all(&repo).unwrap();
    line(&repo, &["init", "-q"]).unwrap();
    line(
        &repo,
        &[
            "-c",
            "user.name=Tester",
            "-c",
            "user.email=test@example.test",
            "commit",
            "--allow-empty",
            "-qm",
            "base",
        ],
    )
    .unwrap();
    let base = commit_ref(&repo, "HEAD").unwrap();
    let mut fixture: Value =
        serde_json::from_str(include_str!("../../tests/fixtures/conduit.json")).unwrap();
    fs::write(repo.join("lib.rs"), "staged content").unwrap();
    line(&repo, &["add", "lib.rs"]).unwrap();
    fs::write(repo.join("lib.rs"), "unstaged content").unwrap();
    fixture["differential.querydiffs"]["8"]["sourceControlBaseRevision"] = json!(base);
    fixture["differential.getrawdiff"] = json!("diff --git a/lib.rs b/lib.rs\nnew file mode 100644\n--- /dev/null\n+++ b/lib.rs\n@@ -0,0 +1 @@\n+fn demo() {}\n");
    let params = json!({"url":"https://source.example/D7","repo":repo});
    let mut host = Host::new(&params).unwrap();
    host.fixture = Some(Box::new(|req| {
        let name = req.url().path().strip_prefix("/api/").unwrap();
        let response = fixture.get(name).expect("unexpected Conduit request");
        Ok(json!({"result":response,"error_code":null}))
    }));
    let imported = handle(&host, "import", &params, &dir).unwrap();
    assert_eq!(imported["info"]["kind"], "phabricator");
    assert_eq!(imported["snapshot"]["base"], base);
    assert_eq!(imported["snapshot"]["files"][0]["new"], "lib.rs");
    let head = imported["snapshot"]["head"].as_str().unwrap();
    assert_eq!(
        line(&repo, &["show", &format!("{head}:lib.rs")]).unwrap(),
        "fn demo() {}"
    );
    assert_eq!(imported["discussions"][0]["body"], "Why these lines?");
    assert_eq!(commit_ref(&repo, "HEAD").unwrap(), base);
    assert_eq!(line(&repo, &["show", ":lib.rs"]).unwrap(), "staged content");
    assert_eq!(
        fs::read_to_string(repo.join("lib.rs")).unwrap(),
        "unstaged content"
    );
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn differential_resumes_partial_publication_without_duplicating_inlines() {
    let dir = env::temp_dir().join(unique());
    fs::create_dir(&dir).unwrap();
    let data: Value =
        serde_json::from_str(include_str!("../../tests/fixtures/conduit.json")).unwrap();
    let p = json!({"url":"https://source.example/D7","operation":"two","remoteBase":"abc1234","key":"8","body":"Summary","verdict":"REQUEST_CHANGES","comments":[{"path":"lib.rs","side":"LEFT","start_line":3,"line":4,"body":"Simplify this"}]});
    let writes = RefCell::new(Vec::new());
    let fail = Cell::new(true);
    let mut h = Host::new(&p).unwrap();
    h.fixture = Some(Box::new(|req| {
        let name = req.url().path().trim_start_matches("/api/");
        let body = reqwest::Url::parse(&format!(
            "https://example.test/?{}",
            std::str::from_utf8(req.body().unwrap().as_bytes().unwrap()).unwrap()
        ))
        .unwrap();
        let params: Value =
            serde_json::from_str(&body.query_pairs().find(|(k, _)| k == "params").unwrap().1)
                .unwrap();
        if name.starts_with("differential.create") {
            writes.borrow_mut().push(name.to_string())
        }
        if name == "differential.createinline" {
            assert_eq!(params["lineLength"], 1);
            assert_eq!(params["isNewFile"], false)
        }
        if name == "differential.createcomment" {
            assert_eq!(params["action"], "reject");
            assert_eq!(params["attach_inlines"], true);
            if fail.replace(false) {
                return Ok(
                    json!({"error_code":"ERR-INVALID-AUTH","error_info":"expired token: test-secret"}),
                );
            }
        }
        Ok(json!({"error_code":null,"result":data[name]}))
    }));
    let info = h.info().unwrap();
    assert_eq!(info["clone"], "https://source.example/demo.git");
    assert_eq!(h.discussions(&info).unwrap()[0]["line"], 5);
    assert_eq!(handle(&h, "publish", &p, &dir).unwrap_err(), AUTH_REQUIRED);
    assert_eq!(handle(&h, "publish", &p, &dir).unwrap()["id"], 13);
    assert_eq!(
        &*writes.borrow(),
        &[
            "differential.createinline",
            "differential.createcomment",
            "differential.createcomment"
        ]
    );
    fs::remove_dir_all(dir).unwrap();
}
#[test]
fn companion_reviews_publish_only_the_committed_patch() {
    let dir = env::temp_dir().join(unique());
    let repo = dir.join("workspace");
    let remote = dir.join("fork.git");
    fs::create_dir_all(&repo).unwrap();
    line(&repo, &["init", "-q"]).unwrap();
    line(
        &repo,
        &[
            "-c",
            "user.name=Tester",
            "-c",
            "user.email=test@example.test",
            "commit",
            "--allow-empty",
            "-qm",
            "base",
        ],
    )
    .unwrap();
    line(&dir, &["init", "--bare", "-q", remote.to_str().unwrap()]).unwrap();
    // Route this one fixture destination to a local bare repository.
    line(
        &repo,
        &[
            "config",
            &format!("url.{}.insteadOf", remote.display()),
            "https://github.com/tester/demo.git",
        ],
    )
    .unwrap();
    let base = commit_ref(&repo, "HEAD").unwrap();
    let suggestion=crate::git::call("commit",&json!({"repo":repo,"head":base,"patch":"diff --git a/new b/new\nnew file mode 100644\n--- /dev/null\n+++ b/new\n@@ -0,0 +1 @@\n+suggested\n"}),&dir).unwrap();
    for github in [true, false] {
        let p = json!({"repo":repo,"url":if github{"https://github.com/example/demo/pull/7"}else{"https://source.example/D7"},"key":if github{"def1234"}else{"8"},"remoteBase":"abc1234","destination":"tester/demo","operation":"companion","token":"test-access","head":base,"branch":suggestion["branch"],"patch":suggestion["patch"]});
        let data: Value = serde_json::from_str(if github {
            include_str!("../../tests/fixtures/github.json")
        } else {
            include_str!("../../tests/fixtures/conduit.json")
        })
        .unwrap();
        let writes = Cell::new(0);
        let mut host = Host::new(&p).unwrap();
        host.fixture = Some(Box::new(|req| {
            let path = req.url().path();
            if github {
                if req.method() == "GET" {
                    return Ok(data[path].clone());
                }
                assert_eq!(path, "/repos/contributor/demo/pulls");
                let body: Value =
                    serde_json::from_slice(req.body().unwrap().as_bytes().unwrap()).unwrap();
                assert_eq!(body["base"], "topic");
                assert!(body["head"]
                    .as_str()
                    .unwrap()
                    .starts_with("tester:pear-of-eyes/suggestion-"));
                writes.set(writes.get() + 1);
                return Ok(json!({"number":2}));
            }
            let name = path.trim_start_matches("/api/");
            let value = match name {
                "differential.createrawdiff" => json!({"id":9,"phid":"PHID-DIFF-suggestion"}),
                "differential.revision.edit" => {
                    writes.set(writes.get() + 1);
                    json!({"object":{"id":9}})
                }
                _ => data[name].clone(),
            };
            Ok(json!({"result":value,"error_code":null}))
        }));
        let mut modified = p.clone();
        modified["patch"] = json!("other changes");
        assert!(handle(&host, "companion", &modified, &dir).is_err());
        for _ in 0..2 {
            handle(&host, "companion", &p, &dir).unwrap();
        }
        assert_eq!(writes.get(), 1);
    }
    assert_eq!(
        commit_ref(&remote, suggestion["branch"].as_str().unwrap()).unwrap(),
        suggestion["head"]
    );
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn github_draft_retries_only_a_definitively_rejected_mutation() {
    let dir = env::temp_dir().join(unique());
    fs::create_dir(&dir).unwrap();
    let fixture: Value =
        serde_json::from_str(include_str!("../../tests/fixtures/github.json")).unwrap();
    let p = json!({"url":"https://github.com/example/demo/pull/7","token":"test-access",
        "remoteBase":"abc1234","key":"def1234","body":"",
        "previous":{"id":14,"body":"","comments":{}},
        "comments":[{"localId":"first","path":"lib.rs","side":"RIGHT","line":4,"body":"Review this"}]});
    let root = "addPullRequestReviewThread";
    for (case, data, path, may_have_applied) in [
        (
            "partial",
            json!({root:{"thread":null}}),
            json!([root]),
            true,
        ),
        ("nested", Value::Null, json!([root, "thread"]), true),
        ("rejected", json!({root:null}), json!([root]), false),
    ] {
        let mut params = p.clone();
        params["operation"] = json!(case);
        let attempts = Cell::new(0);
        let mut h = Host::new(&params).unwrap();
        h.fixture = Some(Box::new(|req| {
            Ok(match req.url().path() {
                "/repos/example/demo/pulls/7/reviews/14" => {
                    json!({"state":"PENDING","node_id":"review14","commit_id":"def1234","body":""})
                }
                "/repos/example/demo/pulls/7/reviews/14/comments" => json!([]),
                "/graphql" => {
                    attempts.set(attempts.get() + 1);
                    if attempts.get() == 1 {
                        json!({"data":data,"errors":[{"type":"FORBIDDEN","message":"Resource not accessible by personal access token","path":path}]})
                    } else {
                        json!({"data":{root:{"thread":{"comments":{"nodes":[{"id":"comment1"}]}}}}})
                    }
                }
                path => fixture
                    .get(path)
                    .expect("unexpected GitHub request")
                    .clone(),
            })
        }));
        let error = handle(&h, "githubDraft", &params, &dir).unwrap_err();
        if may_have_applied {
            assert!(error.contains("may have applied"));
            assert!(handle(&h, "githubDraft", &params, &dir)
                .unwrap_err()
                .contains("may already have reached"));
            assert!(handle(&h, "githubDraftProgress", &params, &dir)
                .unwrap_err()
                .contains("uncertain"));
            assert_eq!(attempts.get(), 1);
        } else {
            assert_eq!(error, GITHUB_AUTH_REQUIRED);
            let draft = handle(&h, "githubDraft", &params, &dir).unwrap();
            assert_eq!(draft["comments"]["first"]["id"], "comment1");
            assert_eq!(attempts.get(), 2);
        }
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn github_draft_reuses_pending_review_and_only_changes_selected_threads() {
    let dir = env::temp_dir().join(unique());
    fs::create_dir(&dir).unwrap();
    let fixture: Value =
        serde_json::from_str(include_str!("../../tests/fixtures/github.json")).unwrap();
    let url = "https://github.com/example/demo/pull/7";
    let review = RefCell::new(
        json!({"id":14, "node_id":"review14","state":"PENDING","commit_id":"def1234","body":""}),
    );
    let comments = RefCell::new(vec![json!({"node_id":"web","body":"From browser"})]);
    let reject_second = Cell::new(true);
    let writes = RefCell::new(Vec::new());
    let comment = json!({"localId":"first","path":"lib.rs","side":"RIGHT","start_line":2,"start_side":"RIGHT","line":4,"body":"First"});
    let another =
        json!({"localId":"second","path":"lib.rs","side":"RIGHT","line":6,"body":"Second"});
    let mut p = json!({"url":url,"operation":"first-save","token":"test-access","remoteBase":"abc1234","key":"def1234","body":"Overview","comments":[comment,another]});
    let params = p.clone();
    let mut h = Host::new(&params).unwrap();
    h.fixture = Some(Box::new(|req| {
        let path = req.url().path();
        if req.method() == "GET" {
            return Ok(match path {
                "/repos/example/demo/pulls/7" => fixture[path].clone(),
                "/repos/example/demo/pulls/7/reviews/14" => review.borrow().clone(),
                "/repos/example/demo/pulls/7/reviews/14/comments" => json!(*comments.borrow()),
                _ => panic!("Unexpected GET {path}"),
            });
        }
        let payload: Value =
            serde_json::from_slice(req.body().unwrap().as_bytes().unwrap()).unwrap();
        if path == "/repos/example/demo/pulls/7/reviews" {
            assert!(payload.get("event").is_none());
            assert_eq!(payload["commit_id"], "def1234");
            writes.borrow_mut().push("create");
            review.borrow_mut()["body"] = payload["body"].clone();
            return Ok(review.borrow().clone());
        }
        assert_eq!(path, "/graphql");
        let query = payload["query"].as_str().unwrap();
        let input = &payload["variables"]["input"];
        let data = if query.contains("addPullRequestReviewThread(") {
            if input["line"] == 6 && reject_second.replace(false) {
                return Ok(
                    json!({"errors":[{"type":"UNPROCESSABLE","message":"Temporary validation failure"}]}),
                );
            }
            assert_eq!(input["pullRequestReviewId"], "review14");
            if input["line"] == 4 {
                assert_eq!(input["startSide"], "RIGHT");
                assert_eq!(input["startLine"], 2);
            }
            let id = format!("c{}", input["line"]);
            comments
                .borrow_mut()
                .push(json!({"node_id":id,"body":input["body"]}));
            writes.borrow_mut().push("add");
            json!({"addPullRequestReviewThread":{"thread":{"comments":{"nodes":[{"id":id}]}}}})
        } else if query.contains("updatePullRequestReviewComment(") {
            let mut remote = comments.borrow_mut();
            let c = remote
                .iter_mut()
                .find(|c| c["node_id"] == input["pullRequestReviewCommentId"])
                .unwrap();
            c["body"] = input["body"].clone();
            writes.borrow_mut().push("edit");
            json!({"updatePullRequestReviewComment":{"pullRequestReviewComment":{"id":c["node_id"]}}})
        } else if query.contains("deletePullRequestReviewComment(") {
            assert_eq!(input["id"], "c6");
            comments
                .borrow_mut()
                .retain(|c| c["node_id"] != input["id"]);
            writes.borrow_mut().push("remove");
            json!({"deletePullRequestReviewComment":{"clientMutationId":null}})
        } else {
            assert!(query.contains("updatePullRequestReview("));
            assert_eq!(input["pullRequestReviewId"], "review14");
            review.borrow_mut()["body"] = input["body"].clone();
            writes.borrow_mut().push("summary");
            json!({"updatePullRequestReview":{"pullRequestReview":{"id":"review14"}}})
        };
        Ok(json!({"data":data}))
    }));
    let started = handle(&h, "githubDraftStart", &p, &dir).unwrap();
    assert_eq!(handle(&h, "githubDraftStart", &p, &dir).unwrap(), started);
    p["previous"] = started;
    assert!(handle(&h, "githubDraft", &p, &dir)
        .unwrap_err()
        .contains("validation failure"));
    let partial = handle(&h, "githubDraftProgress", &p, &dir).unwrap();
    assert_eq!(partial["comments"]["first"]["id"], "c4");
    assert!(partial["comments"].get("second").is_none());
    let first = handle(&h, "githubDraft", &p, &dir).unwrap();
    assert_eq!(first["id"], 14);
    assert_eq!(first["comments"]["first"]["id"], "c4");
    assert_eq!(handle(&h, "githubDraft", &p, &dir).unwrap(), first);
    p["previous"] = first;
    p["comments"] = json!([comment]);
    p["comments"][0]["body"] = json!("Revised");
    p["body"] = json!("Polished overview");
    p["operation"] = json!("second-save");
    let second = handle(&h, "githubDraft", &p, &dir).unwrap();
    assert_eq!(handle(&h, "githubDraftProgress", &p, &dir).unwrap(), second);
    assert_eq!(handle(&h, "githubDraft", &p, &dir).unwrap(), second);
    assert_eq!(second["id"], 14);
    assert_eq!(second["comments"]["first"]["id"], "c4");
    assert_eq!(comments.borrow()[0]["body"], "From browser");
    p["previous"] = second;
    comments.borrow_mut()[1]["body"] = json!("Edited on GitHub");
    assert!(handle(&h, "githubDraft", &p, &dir)
        .unwrap_err()
        .contains("edited on GitHub"));
    review.borrow_mut()["state"] = json!("COMMENTED");
    assert!(handle(&h, "githubDraft", &p, &dir)
        .unwrap_err()
        .contains("submitted"));
    p["key"] = json!("old");
    assert!(handle(&h, "githubDraft", &p, &dir)
        .unwrap_err()
        .contains("revision changed"));
    assert_eq!(
        *writes.borrow(),
        ["create", "add", "add", "edit", "remove", "summary"]
    );
    fs::remove_dir_all(dir).unwrap();
}
