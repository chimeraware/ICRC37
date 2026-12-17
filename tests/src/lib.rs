//! End-to-end calls on a private PocketIC instance, encoded against the published DID.
#[cfg(test)]
mod contract {
    use candid::{
        types::{Type, TypeEnv},
        IDLArgs, Principal,
    };
    use candid_parser::{check_prog, parse_idl_args};
    use pocket_ic::PocketIc;
    use std::{env, fs};

    const DID: &str = include_str!("../../icrc37plus_token_backend.did");
    const WASM: &[u8] =
        include_bytes!("../../target/wasm32-unknown-unknown/release/icrc37plus_token_backend.wasm");
    fn user(n: u8) -> Principal {
        Principal::self_authenticating([n; 32])
    }

    struct Fixture {
        pic: PocketIc,
        id: Principal,
        env: TypeEnv,
        actor: Type,
    }

    impl Fixture {
        fn new(wasm: &[u8]) -> Self {
            let mut env = TypeEnv::new();
            let actor = check_prog(&mut env, &DID.parse().unwrap())
                .unwrap()
                .unwrap();
            let pic = PocketIc::new();
            let id = pic.create_canister_with_settings(Some(user(1)), None);
            pic.install_canister(
                id,
                wasm.to_vec(),
                parse_idl_args("(null)").unwrap().to_bytes().unwrap(),
                Some(user(1)),
            );
            Self {
                pic,
                id,
                env,
                actor,
            }
        }

        fn call(&self, sender: u8, method: &str, args: &str) -> String {
            let func = self.env.get_method(&self.actor, method).unwrap();
            let args = parse_idl_args(args)
                .unwrap()
                .to_bytes_with_types(&self.env, &func.args)
                .unwrap();
            let result = if func.is_query() {
                self.pic.query_call(self.id, user(sender), method, args)
            } else {
                self.pic.update_call(self.id, user(sender), method, args)
            }
            .unwrap_or_else(|e| panic!("{method}: {e:?}"));
            IDLArgs::from_bytes_with_types(&result, &self.env, &func.rets)
                .unwrap()
                .to_string()
        }
        fn expect(&self, sender: u8, method: &str, args: &str, expected: &str) {
            let out = self.call(sender, method, args);
            assert!(
                out.contains(expected),
                "{method} expected {expected}, got {out}"
            );
        }
        fn stock(&self, count: u8) {
            let records=(0..count).map(|i|format!(r#"record {{ {i}; record {{ name="Art {i}"; description="Demo"; image_url="/{i}.svg"; is_layered=true; layers=opt vec {{"base:blue.webp"}} }} }}"#)).collect::<Vec<_>>().join(";");
            self.expect(
                1,
                "batch_set_nft_metadata",
                &format!("(vec {{{records}}})"),
                "Ok",
            );
        }
        fn upgrade(&self) {
            self.pic
                .upgrade_canister(self.id, WASM.to_vec(), vec![], Some(user(1)))
                .unwrap();
        }
    }

    #[test]
    fn roles_and_inventory() {
        let f = Fixture::new(WASM);
        f.expect(1, "icrc7_total_supply", "()", "0 : nat64");
        f.expect(2, "batch_set_nft_metadata", "(vec {})", "Err");
        f.expect(
            1,
            "remove_admin",
            &format!("(principal \"{}\")", user(1)),
            "Err",
        );
        f.expect(
            1,
            "add_admin",
            &format!("(principal \"{}\",variant {{Functional}})", user(1)),
            "Err",
        );
        f.expect(
            1,
            "add_admin",
            &format!("(principal \"{}\",variant {{Functional}})", user(2)),
            "Ok",
        );
        f.expect(
            2,
            "update_collection_details",
            "(record {name=opt \"Example\"})",
            "Ok",
        );
        f.expect(
            2,
            "update_collection_details",
            "(record {royalties=opt 100})",
            "Err",
        );
        f.expect(
            2,
            "admin_transfer_icp_to_royalty_recipient",
            "(1,null,null)",
            "Unauthorized",
        );
        f.expect(
            2,
            "admin_refund_payment",
            &format!(
                "(principal \"{}\", principal \"{}\",1,null,null)",
                user(2),
                f.id
            ),
            "Only system admins",
        );
        f.stock(3);
        f.expect(2, "icrc7_total_supply", "()", "3 : nat64");
        f.expect(
            2,
            "airdrop_nfts",
            &format!("(vec {{principal \"{}\"}})", user(3)),
            "Err",
        );
        f.expect(
            1,
            "airdrop_nfts",
            &format!("(vec {{principal \"{}\"}})", user(3)),
            "Ok",
        );
        f.expect(
            1,
            "icrc7_balance_of",
            &format!("(vec {{ {} }})", account(3)),
            "1 : nat64",
        );
    }
    fn account(n: u8) -> String {
        format!("record {{owner=principal \"{}\"}}", user(n))
    }

    fn approved(owner: u8, spender: u8) -> String {
        format!("({}, {}, 0)", account(owner), account(spender))
    }
    fn approve(spender: u8) -> String {
        format!(
            "(vec {{record {{token_id=0;spender={}}}}})",
            account(spender)
        )
    }
    fn assign(owner: u8) -> String {
        format!("(0,{})", account(owner))
    }

    #[test]
    fn approvals_follow_ownership() {
        let f = Fixture::new(WASM);
        f.stock(1);
        f.expect(1, "admin_assign_token_owner", &assign(2), "Ok");
        f.expect(1, "admin_assign_token_owner", &assign(3), "Err");
        f.expect(3, "icrc37_approve_tokens", &approve(4), "Unauthorized");
        f.expect(2, "icrc37_approve_tokens", &approve(4), "Ok");
        f.expect(2, "icrc37_is_approved", &approved(2, 4), "true");
        f.expect(2, "icrc37_is_approved", &approved(3, 4), "false");
        let direct = format!("(vec {{record {{token_id=0; to={}}}}})", account(3));
        f.expect(3, "icrc7_transfer", &direct, "Unauthorized");
        f.expect(2, "icrc7_transfer", &direct, "Ok");
        f.expect(3, "icrc37_is_approved", &approved(3, 4), "false");
        let delegated = format!(
            r#"(vec {{record {{token_id=0; from={}; to={}; memo=opt blob "sale_amount=77;sale_fee=3"}}}})"#,
            account(3),
            account(5)
        );
        f.expect(4, "icrc37_transfer_from", &delegated, "Unauthorized");
        f.expect(3, "icrc37_approve_tokens", &approve(4), "Ok");
        f.expect(3, "icrc37_approve_tokens", &approve(6), "Ok");
        f.expect(4, "icrc37_transfer_from", &delegated, "Ok");
        f.expect(5, "icrc37_is_approved", &approved(5, 6), "false");
        f.expect(5, "icrc7_owner_of", "(vec {0})", &user(5).to_string());
        f.expect(5, "icrc3_get_transactions", "(record {})", "77 : nat");
        f.expect(
            5,
            "icrc37_approve_collection",
            &format!("(record {{spender={};expires_at=opt 1}})", account(7)),
            "Ok",
        );
        f.expect(5, "icrc37_is_approved", &approved(5, 7), "false");
        f.expect(
            5,
            "icrc37_approve_collection",
            &format!("(record {{spender={}}})", account(7)),
            "Ok",
        );
        f.expect(
            5,
            "icrc37_listing_eligibility",
            &approved(5, 7),
            "marketplace_approved = true",
        );
    }

    #[test]
    fn schedule_and_bundle_limits() {
        let f = Fixture::new(WASM);
        f.stock(2);
        f.expect(2, "mint", "(null)", "Err");
        f.expect(
            1,
            "update_collection_details",
            "(record {pricing_enabled=opt true})",
            "Ok",
        );
        f.expect(1,"update_mint_schedule",r#"(record { name="Early";active=opt true; whitelist_only=opt true; bundle_prices=vec {record {quantity=1;price=0}}})"#,"Ok");
        f.expect(2, "is_minting_active", "()", "false, true");
        f.expect(2, "mint", "(null)", "Err");
        f.expect(
            1,
            "add_to_whitelist",
            &format!("(vec {{principal \"{}\"}})", user(2)),
            "Ok",
        );
        f.expect(2, "mint_bundle", "(3,null)", "Err");
        f.expect(
            2,
            "icrc7_balance_of",
            &format!("(vec {{ {} }})", account(2)),
            "0 : nat64",
        );
        f.expect(2, "mint_bundle", "(2,opt \"Early\")", "Ok");
        f.expect(
            2,
            "icrc7_balance_of",
            &format!("(vec {{ {} }})", account(2)),
            "2 : nat64",
        );
        f.expect(1, "remove_mint_schedule", "(\"Early\")", "Ok");
        f.expect(1, "remove_mint_schedule", "(\"Early\")", "Err");
    }

    #[test]
    fn paid_mint_uses_matching_ledger_and_releases_failed_reservations() {
        let f = Fixture::new(WASM);
        let mock = f.pic.create_canister();
        f.pic.install_canister(
            mock,
            include_bytes!("../../target/wasm32-unknown-unknown/release/examples/mock_ledger.wasm")
                .to_vec(),
            vec![],
            None,
        );
        f.stock(2);
        f.expect(
            1,
            "update_collection_details",
            "(record {pricing_enabled=opt true})",
            "Ok",
        );
        f.expect(1,"update_mint_schedule",&format!(r#"(record {{ name="First";active=opt true; token_canister_id=opt principal "{}";bundle_prices=vec {{record {{quantity=1;price=12}}}} }})"#,f.id),"Ok");
        let schedule = |price| {
            format!(
                r#"(record {{name="Paid";active=opt true;token_canister_id=opt principal "{mock}";token_fee=opt 5;bundle_prices=vec {{record {{quantity=2;price={price}}}}}}})"#
            )
        };
        f.expect(1, "update_mint_schedule", &schedule(99), "Ok");
        f.expect(3, "mint_bundle", "(2,null)", "Insufficient allowance");
        f.expect(2, "mint_bundle", "(2,null)", "TemporarilyUnavailable");
        f.expect(1, "update_mint_schedule", &schedule(100), "Ok");
        f.expect(2, "mint_bundle", "(2,null)", "Ok");
        f.expect(2, "icrc3_get_transactions", "(record {})", "ledger_tx:42");
        f.expect(
            2,
            "icrc7_balance_of",
            &format!("(vec {{ {} }})", account(2)),
            "2 : nat64",
        );
    }

    #[test]
    fn assets_and_chunks() {
        let f = Fixture::new(WASM);
        f.stock(1);
        f.expect(
            1,
            "http_request",
            r#"(record {method="GET"; url="/0.svg"; headers=vec {}; body=blob ""})"#,
            "asset/blue.webp",
        );
        let init =
            r#"(record {key=opt "art";content_type="text/plain";total_size=6;chunk_size=3})"#;
        f.expect(2, "chunk_upload_init", init, "Err");
        f.expect(1, "chunk_upload_init", init, "Ok");
        f.expect(
            1,
            "chunk_upload",
            r#"(record {key="art";chunk_index=1;data=blob "ab"})"#,
            "Err",
        );
        f.expect(
            1,
            "chunk_upload",
            r#"(record {key="art";chunk_index=1;data=blob "def"})"#,
            "complete = false",
        );
        f.expect(1, "chunk_upload_status", "(\"art\")", "chunks_received = 1");
        f.expect(
            1,
            "chunk_upload",
            r#"(record {key="art";chunk_index=0;data=blob "abc"})"#,
            "complete = true",
        );
        let get = r#"(record {method="GET";url="/art?download=true";headers=vec {};body=blob ""})"#;
        f.expect(2, "http_request", get, "abcdef");
        f.expect(1, "delete_asset", "(\"art\")", "Ok");
        f.expect(2, "http_request", get, "404");
    }

    fn verify_upgrade(previous: &[u8]) {
        let f = Fixture::new(previous);
        f.stock(2);
        f.expect(1, "admin_assign_token_owner", &assign(2), "Ok");
        f.expect(2, "icrc37_approve_tokens", &approve(4), "Ok");
        f.expect(
            1,
            "upload",
            r#"(record {key=opt "sample";content_type="text/plain";data=blob "hello"})"#,
            "Ok",
        );
        f.expect(
            1,
            "update_collection_details",
            "(record {name=opt \"Before\"})",
            "Ok",
        );
        f.expect(
            1,
            "manage_archives",
            &format!(
                "(vec {{record {{canister_id=principal \"{}\";start=0;end=1}}}},true)",
                f.id
            ),
            "Ok",
        );
        let history = f.call(1, "icrc3_get_transactions", "(record {})");
        f.upgrade();
        assert_eq!(history, f.call(1, "icrc3_get_transactions", "(record {})"));
        f.expect(1, "get_admins", "()", &user(1).to_string());
        f.expect(2, "icrc7_name", "()", "Before");
        f.expect(2, "icrc7_owner_of", "(vec {0})", &user(2).to_string());
        f.expect(2, "icrc37_is_approved", &approved(2, 4), "true");
        f.expect(2, "icrc3_get_archives", "()", &f.id.to_string());
        f.expect(2, "get_asset_info", "(\"sample\")", "5 : nat64");
        f.expect(
            1,
            "admin_assign_token_owner",
            &format!("(1,{})", account(3)),
            "Ok",
        );
    }
    #[test]
    fn same_version_upgrade() {
        verify_upgrade(WASM);
    }
    #[test]
    #[ignore = "requires a locally built predecessor Wasm"]
    fn previous_version_upgrade() {
        verify_upgrade(&fs::read(env::var("PREVIOUS_WASM").unwrap()).unwrap());
    }

    #[test]
    fn large_asset_streams_without_repeating_first_page() {
        use candid::{decode_one, encode_one, CandidType, Deserialize};
        #[derive(CandidType)]
        struct Chunk {
            key: String,
            chunk_index: u64,
            data: Vec<u8>,
        }
        #[derive(CandidType, Deserialize)]
        struct Token {
            key: String,
            index: u64,
            content_encoding: String,
            sha256: Option<Vec<u8>>,
        }
        #[derive(CandidType, Deserialize)]
        enum Strategy {
            Callback { token: Token },
        }
        #[derive(CandidType, Deserialize)]
        struct Response {
            body: Vec<u8>,
            streaming_strategy: Option<Strategy>,
        }
        #[derive(CandidType, Deserialize)]
        struct Page {
            body: Vec<u8>,
            token: Option<Token>,
        }
        let f = Fixture::new(WASM);
        f.expect(1,"chunk_upload_init",r#"(record {key=opt "large";content_type="application/octet-stream";total_size=2000000;chunk_size=1000000})"#,"Ok");
        for i in 0..2 {
            let payload = encode_one(Chunk {
                key: "large".into(),
                chunk_index: i,
                data: vec![i as u8; 1_000_000],
            })
            .unwrap();
            let out = f
                .pic
                .update_call(f.id, user(1), "chunk_upload", payload)
                .unwrap();
            assert!(IDLArgs::from_bytes_with_types(
                &out,
                &f.env,
                &f.env.get_method(&f.actor, "chunk_upload").unwrap().rets
            )
            .unwrap()
            .to_string()
            .contains("Ok"));
        }
        let method = f.env.get_method(&f.actor, "http_request").unwrap();
        let request =
            parse_idl_args(r#"(record {method="GET";url="/large";headers=vec {};body=blob ""})"#)
                .unwrap()
                .to_bytes_with_types(&f.env, &method.args)
                .unwrap();
        let result = f
            .pic
            .query_call(f.id, user(2), "http_request", request)
            .unwrap();
        let mut first: Response = decode_one(&result).unwrap();
        let Strategy::Callback { token } = first.streaming_strategy.unwrap();
        assert_eq!(token.index, 1);
        let out = f
            .pic
            .query_call(
                f.id,
                user(2),
                "http_request_streaming_callback",
                encode_one(token).unwrap(),
            )
            .unwrap();
        let second: Page = decode_one(&out).unwrap();
        assert!(second.token.is_none());
        first.body.extend(second.body);
        assert_eq!(first.body.len(), 2_000_000);
        assert!(first.body[..1_000_000].iter().all(|b| *b == 0));
        assert!(first.body[1_000_000..].iter().all(|b| *b == 1));
    }

    #[test]
    fn concurrent_mints_cannot_claim_the_same_inventory() {
        let f = Fixture::new(WASM);
        let ledger = f.pic.create_canister();
        f.pic.install_canister(
            ledger,
            include_bytes!("../../target/wasm32-unknown-unknown/release/examples/mock_ledger.wasm")
                .to_vec(),
            vec![],
            None,
        );
        f.stock(1);
        f.expect(
            1,
            "update_collection_details",
            "(record {pricing_enabled=opt true})",
            "Ok",
        );
        f.expect(1,"update_mint_schedule",&format!(r#"(record {{ name="Paid"; active=opt true; token_canister_id=opt principal "{ledger}";token_fee=opt 5;bundle_prices=vec {{record {{quantity=1;price=100}}}} }})"#),"Ok");
        let args = parse_idl_args("(null)").unwrap().to_bytes().unwrap();
        let a = f.pic.submit_call(f.id, user(2), "mint", args).unwrap();
        let b = f
            .pic
            .submit_call(
                f.id,
                user(2),
                "mint",
                parse_idl_args("(opt \"Paid\")")
                    .unwrap()
                    .to_bytes()
                    .unwrap(),
            )
            .unwrap();
        let results = [a, b].map(|msg| {
            IDLArgs::from_bytes_with_types(
                &f.pic.await_call(msg).unwrap(),
                &f.env,
                &f.env.get_method(&f.actor, "mint").unwrap().rets,
            )
            .unwrap()
            .to_string()
        });
        assert_eq!(results.iter().filter(|s| s.contains("Ok")).count(), 1);
        assert_eq!(
            results
                .iter()
                .filter(|s| s.contains("Not enough unminted"))
                .count(),
            1
        );
        assert_eq!(
            f.call(2, "icrc3_get_transactions", "(record {})")
                .matches("ledger_tx:42")
                .count(),
            1
        );
    }

    // Run the exact Candid inputs shown in the local walkthrough.
    #[test]
    fn walkthrough_matches_the_published_interface() {
        let f = Fixture::new(WASM);
        let guide = include_str!("../../docs/INTEGRATION.md");
        let mut calls = 0;
        for example in guide.split("\nnft_call ").skip(1) {
            let (method, rest) = example.split_once(" '").unwrap();
            let args = rest.split_once('\'').unwrap().0;
            let out = f.call(1, method, args);
            if !f.env.get_method(&f.actor, method).unwrap().is_query() {
                assert!(out.contains("Ok"), "{method}: {out}");
            }
            calls += 1;
        }
        assert_eq!(calls, 9);
        f.expect(
            1,
            "icrc7_balance_of",
            &format!("(vec {{ {} }})", account(1)),
            "1 : nat64",
        );
    }
}
