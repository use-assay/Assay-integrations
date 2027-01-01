//! Runs the compiled contracts, and keeps `docs/gate-behaviour.md` equal to what
//! they did.
//!
//! `make evidence` checks. `UPDATE_EVIDENCE=1 make evidence` writes new figures.

use assay_example_allowlist::AllowlistClient;
use assay_example_vault::VaultClient;
use assay_gate::{Safety, MECH_AUTH_REVOCABLE, MECH_CLAWBACK_ENABLED};
use assay_guard::{Policy, Refusal};
use assay_safety_registry::{SafetyRegistryClient, MAX_PREIMAGE_VERSION};
use soroban_sdk::testutils::{Address as _, Ledger};
use soroban_sdk::token::StellarAssetClient;
use soroban_sdk::{contract, contractimpl, Address, BytesN, Env};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

const DAY: u64 = 24 * 60 * 60;
const NOW: u64 = 1_800_000_000;
const ISSUER_POWERS: u32 = MECH_AUTH_REVOCABLE | MECH_CLAWBACK_ENABLED;
const CUSTODY: Policy = Policy {
    max_severity: 2,
    max_age_secs: DAY,
    refused_mechanics: ISSUER_POWERS,
};

mod probe {
    use soroban_sdk::{contractclient, Address, Env};
    #[contractclient(name = "Client")]
    #[allow(dead_code)]
    pub trait Probe {
        fn check(
            env: Env,
            registry: Address,
            asset: Address,
            max_severity: u32,
            max_age_secs: u64,
            refused_mechanics: u32,
        ) -> Result<(), assay_guard::Refusal>;
    }
}

/// Says a clawback-capable asset is harmless, which the real registry refuses to store.
#[contract]
struct SelfContradicting;

#[contractimpl]
impl SelfContradicting {
    pub fn get_safety(env: Env, _asset: Address) -> Option<Safety> {
        Some(Safety {
            severity: 0,
            flags: MECH_CLAWBACK_ENABLED,
            evidence_hash: BytesN::from_array(&env, &[7; 32]),
            attested_at: env.ledger().timestamp(),
            preimage_version: MAX_PREIMAGE_VERSION,
        })
    }
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn wasm(dir: &str, name: &str) -> Vec<u8> {
    let path = root().join(format!("target/{dir}wasm32v1-none/release/{name}.wasm"));
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}. Run `make evidence`", path.display()))
}

struct World {
    env: Env,
    registry: SafetyRegistryClient<'static>,
    probe: probe::Client<'static>,
    asset: Address,
}

impl World {
    fn new() -> Self {
        let env = Env::default();
        env.mock_all_auths();
        env.ledger().set_timestamp(NOW);
        let registry = SafetyRegistryClient::new(
            &env,
            &env.register(wasm("registry/", "assay_safety_registry").as_slice(), ()),
        );
        registry.init(&Address::generate(&env));
        let probe = env.register(wasm("", "evidence_gated").as_slice(), ());
        World {
            asset: env
                .register_stellar_asset_contract_v2(Address::generate(&env))
                .address(),
            probe: probe::Client::new(&env, &probe),
            registry,
            env,
        }
    }

    fn attested(severity: u32, flags: u32) -> Self {
        let world = Self::new();
        let hash = BytesN::from_array(&world.env, &[7; 32]);
        world.registry.attest(
            &world.asset,
            &severity,
            &flags,
            &hash,
            &MAX_PREIMAGE_VERSION,
        );
        world
    }

    fn ask(&self, registry: &Address, policy: &Policy) -> Result<(), Refusal> {
        match self.probe.try_check(
            registry,
            &self.asset,
            &policy.max_severity,
            &policy.max_age_secs,
            &policy.refused_mechanics,
        ) {
            Ok(answer) => answer.map_err(|e| panic!("{e:?}")),
            Err(Ok(refusal)) => Err(refusal),
            Err(Err(e)) => panic!("the probe itself failed: {e:?}"),
        }
    }

    fn check(&self, policy: &Policy) -> Result<(), Refusal> {
        self.ask(&self.registry.address, policy)
    }

    /// What the last call used.
    fn used(&self) -> Figures {
        let r = self.env.cost_estimate().resources();
        [
            r.instructions,
            r.mem_bytes,
            r.memory_read_entries.into(),
            r.write_bytes.into(),
        ]
    }
}

/// Instructions, memory, entries read, bytes written. A size has only the first.
type Figures = [i64; 4];
type Row = (String, Figures);
type Answer = (&'static str, Result<(), Refusal>, Option<Figures>);

/// Every way the guard can answer, with what it cost. The cost is left out where a
/// stand-in had to replace the registry.
fn answers() -> Vec<Answer> {
    let mut out = Vec::new();
    let mut add = |setup, world: &World, answer| out.push((setup, answer, Some(world.used())));

    let clean = World::attested(0, 0);
    let answer = clean.check(&CUSTODY);
    add("Attested clear, just now", &clean, answer);

    let endless = Policy {
        max_age_secs: 0,
        ..CUSTODY
    };
    let answer = clean.check(&endless);
    add("The policy has a freshness window of zero", &clean, answer);

    let answer = clean.ask(&clean.asset, &CUSTODY);
    add(
        "The registry address is another kind of contract",
        &clean,
        answer,
    );

    let world = World::new();
    let answer = world.check(&CUSTODY);
    add("Never attested", &world, answer);

    clean.env.ledger().set_timestamp(NOW + DAY + 1);
    let answer = clean.check(&CUSTODY);
    add("One second past the window", &clean, answer);

    let world = World::attested(4, 48);
    let answer = world.check(&CUSTODY);
    add("Severity 4, no issuer powers", &world, answer);

    let world = World::attested(2, 18);
    let answer = world.check(&CUSTODY);
    add("Severity 2, issuer can freeze", &world, answer);

    let world = World::new();
    let liar = world.env.register(SelfContradicting, ());
    let answer = world.ask(&liar, &CUSTODY);
    out.push(("The registry calls clawback harmless", answer, None));
    out
}

/// The vault, compiled, as a user would call it.
fn vault_costs() -> Vec<Row> {
    let world = World::attested(0, 0);
    let vault = VaultClient::new(
        &world.env,
        &world.env.register(
            wasm("", "assay_example_vault").as_slice(),
            (&world.registry.address, CUSTODY),
        ),
    );
    let holder = Address::generate(&world.env);
    StellarAssetClient::new(&world.env, &world.asset).mint(&holder, &1000);

    let mut rows = Vec::new();
    vault.check(&world.asset);
    rows.push(("vault `check`".into(), world.used()));
    vault.deposit(&holder, &world.asset, &600);
    rows.push(("vault `deposit`, first".into(), world.used()));
    vault.deposit(&holder, &world.asset, &100);
    rows.push(("vault `deposit`, later".into(), world.used()));
    vault.withdraw(&holder, &world.asset, &100);
    rows.push(("vault `withdraw`, no guard".into(), world.used()));
    world.env.ledger().set_timestamp(NOW + DAY + 1);
    assert!(vault.try_deposit(&holder, &world.asset, &100).is_err());
    rows.push(("vault `deposit`, refused".into(), world.used()));
    rows
}

/// The allowlist, compiled. Another contract pays for `check` on every entry.
fn allowlist_costs() -> Vec<Row> {
    let world = World::attested(0, 0);
    let list = AllowlistClient::new(
        &world.env,
        &world.env.register(
            wasm("", "assay_example_allowlist").as_slice(),
            (
                Address::generate(&world.env),
                &world.registry.address,
                CUSTODY,
            ),
        ),
    );
    let mut rows = Vec::new();
    list.list(&world.asset, &(NOW + DAY));
    rows.push(("allowlist `list`".into(), world.used()));
    list.check(&world.asset);
    rows.push(("allowlist `check`".into(), world.used()));
    list.unlist(&world.asset);
    assert!(list.try_check(&world.asset).is_err());
    rows.push(("allowlist `check`, not listed".into(), world.used()));
    rows
}

fn sizes() -> Vec<Row> {
    let size = |name| wasm("", name).len() as i64;
    let (bare, gated) = (size("evidence_bare"), size("evidence_gated"));
    [
        ("size: contract without the guard", bare),
        ("size: the same contract with it", gated),
        ("size: the example vault", size("assay_example_vault")),
        (
            "size: the example allowlist",
            size("assay_example_allowlist"),
        ),
    ]
    .map(|(name, bytes)| (name.to_string(), [bytes, 0, 0, 0]))
    .to_vec()
}

fn measured() -> Vec<Row> {
    let mut rows: Vec<Row> = answers()
        .into_iter()
        .filter_map(|(_, answer, cost)| Some((format!("guard: {}", outcome(answer)), cost?)))
        .collect();
    let world = World::attested(0, 0);
    assert!(world.registry.is_safe(&world.asset, &2, &DAY));
    rows.push(("registry `is_safe`, called directly".into(), world.used()));
    rows.extend(vault_costs());
    rows.extend(allowlist_costs());
    rows.extend(sizes());
    rows
}

fn outcome(answer: Result<(), Refusal>) -> String {
    match answer {
        Ok(()) => "passes".into(),
        Err(refusal) => format!("{refusal:?}"),
    }
}

/// Live attestations: asset code, severity, flags, attested_at.
fn live() -> Vec<(String, u32, u32, u64)> {
    include_str!("../live-attestations.tsv")
        .lines()
        .filter(|l| !l.starts_with('#'))
        .map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            let code = f[0].split('-').next().unwrap();
            (
                code.to_string(),
                f[1].parse().unwrap(),
                f[2].parse().unwrap(),
                f[3].parse().unwrap(),
            )
        })
        .collect()
}
/// When those were read.
const READ_AT: u64 = 1_798_666_579;

fn thousands(n: i64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

/// The generated half of the document. `figures` are the committed ones, so a
/// harmless difference between machines does not rewrite the page.
fn render(figures: &[Row]) -> String {
    let mut s = String::new();
    writeln!(s, "### Every answer the guard gives\n").unwrap();
    writeln!(
        s,
        "Policy: severity at most 2, at most a day old, no freezing, no clawback.\n"
    )
    .unwrap();
    writeln!(s, "| Setup | Answer | Code |\n|---|---|---:|").unwrap();
    for (setup, answer, _) in answers() {
        let code = answer
            .err()
            .map_or(String::new(), |r| (r as u32).to_string());
        writeln!(s, "| {setup} | {} | {code} |", outcome(answer)).unwrap();
    }

    let policy = |max_severity, refused_mechanics| Policy {
        max_severity,
        max_age_secs: DAY,
        refused_mechanics,
    };
    let policies = [CUSTODY, policy(2, 0), policy(4, ISSUER_POWERS)];
    writeln!(s, "\n### Real attestations\n").unwrap();
    writeln!(s, "| Asset | Severity | Flags | Both | Severity only | Issuer powers only | Both, on 2026-12-30 |\n|---|---:|---:|---|---|---|---|").unwrap();
    for (code, severity, flags, attested_at) in live() {
        let world = World::new();
        world.env.ledger().set_timestamp(attested_at);
        let hash = BytesN::from_array(&world.env, &[7; 32]);
        world.registry.attest(
            &world.asset,
            &severity,
            &flags,
            &hash,
            &MAX_PREIMAGE_VERSION,
        );
        let fresh = policies.each_ref().map(|p| outcome(world.check(p)));
        world.env.ledger().set_timestamp(READ_AT);
        let today = outcome(world.check(&CUSTODY));
        writeln!(
            s,
            "| {code} | {severity} | {flags} | {} | {today} |",
            fresh.join(" | ")
        )
        .unwrap();
    }

    let limit = INSTRUCTION_LIMIT;
    writeln!(s, "\n### Cost\n").unwrap();
    writeln!(s, "| Call | Instructions | Share of the limit | Memory, bytes | Entries read | Bytes written |\n|---|---:|---:|---:|---:|---:|").unwrap();
    for (name, [instructions, memory, reads, written]) in
        figures.iter().filter(|r| !r.0.starts_with("size: "))
    {
        let share = *instructions as f64 * 100.0 / limit as f64;
        writeln!(
            s,
            "| {name} | {} | {share:.2}% | {} | {reads} | {written} |",
            thousands(*instructions),
            thousands(*memory)
        )
        .unwrap();
    }

    writeln!(s, "\n### Size\n\n| Compiled contract | Bytes |\n|---|---:|").unwrap();
    for (name, [bytes, ..]) in figures {
        if let Some(name) = name.strip_prefix("size: ") {
            writeln!(s, "| {name} | {} |", thousands(*bytes)).unwrap();
        }
    }
    s
}

/// Mainnet's limit for one transaction, as soroban-sdk 30.1.0 records it for
/// 2026-07-10. The test environment enforces it, so no call here went over.
const INSTRUCTION_LIMIT: i64 = 400_000_000;

const START: &str = "<!-- generated by `make evidence`: do not edit below -->\n";
const END: &str = "<!-- end of generated part -->\n";

#[test]
fn the_document_says_what_the_contracts_do() {
    let costs = root().join("evidence/costs.tsv");
    let page = root().join("docs/gate-behaviour.md");
    let update = std::env::var_os("UPDATE_EVIDENCE").is_some();
    let now = measured();

    if update {
        let mut text = String::from(
            "# name\tinstructions (or bytes, for a size)\tmemory\tentries read\tbytes written\n",
        );
        for (name, [a, b, c, d]) in &now {
            writeln!(text, "{name}\t{a}\t{b}\t{c}\t{d}").unwrap();
        }
        std::fs::write(&costs, text).unwrap();
    }
    let committed: Vec<Row> = std::fs::read_to_string(&costs)
        .unwrap()
        .lines()
        .filter(|l| !l.starts_with('#'))
        .map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            (
                f[0].to_string(),
                [1, 2, 3, 4].map(|i| f[i].parse().unwrap()),
            )
        })
        .collect();

    let names = |rows: &[Row]| rows.iter().map(|r| r.0.clone()).collect::<Vec<_>>();
    assert_eq!(
        names(&now),
        names(&committed),
        "costs.tsv lists other calls"
    );
    for ((name, new), (_, old)) in now.iter().zip(&committed) {
        for (new, old) in new.iter().zip(old) {
            assert!(
                (new - old).abs() * 10 <= *old,
                "{name}: {old} became {new}, more than a tenth. If that is intended, \
                 run `UPDATE_EVIDENCE=1 make evidence` and say why in the commit"
            );
        }
    }

    let text = std::fs::read_to_string(&page).unwrap();
    let (before, rest) = text.split_once(START).expect("start marker");
    let (shown, after) = rest.split_once(END).expect("end marker");
    let wanted = format!("\n{}\n", render(&committed));
    if update {
        std::fs::write(&page, format!("{before}{START}{wanted}{END}{after}")).unwrap();
    } else {
        assert_eq!(shown, wanted, "docs/gate-behaviour.md is out of date");
    }
}

/// The table must not quietly lose a refusal when one is added.
#[test]
fn every_refusal_is_in_the_table() {
    let mut codes: Vec<u32> = answers()
        .into_iter()
        .filter_map(|(_, answer, _)| answer.err().map(|r| r as u32))
        .collect();
    codes.sort();
    assert_eq!(
        codes,
        (1..=Refusal::IssuerCanTakeIt as u32).collect::<Vec<_>>()
    );
}
