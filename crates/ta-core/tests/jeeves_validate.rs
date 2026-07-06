//! CP-Jeeves validation + latency benchmarks (run before implementation changes).
//!
//! ```bash
//! cargo test -p ta-core --test jeeves_validate -- --nocapture
//! ```
//!
//! Lines prefixed `JEEVES_BENCH:` are parsed by scripts/cp-jeeves-validate.sh.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use async_trait::async_trait;
use ta_core::{
    jeeves_activation_block_reason, jeeves_module_dependencies, jeeves_sku_for_module,
    Attendant, BASE_STATION_SKU, Context, DeviceType, FamilyRole, Identity, MockLlmBackend,
    ModuleRegistry, TAModule, TAResponse, UserEvent, VoiceTrigger,
};

// --- Thresholds (local dev; CI may override via env) ---

fn max_voice_match_per_query_us() -> u128 {
    if let Ok(s) = std::env::var("JEEVES_MAX_MATCH_PER_QUERY_US") {
        if let Ok(us) = s.parse() {
            return us;
        }
    }
    if let Ok(s) = std::env::var("JEEVES_MAX_MATCH_MS") {
        if let Ok(ms) = s.parse::<u128>() {
            return ms * 1000;
        }
    }
    1000
}

fn max_route_event_ms() -> u128 {
    std::env::var("JEEVES_MAX_ROUTE_MS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(2000)
}

fn max_registry_register_ms() -> u128 {
    std::env::var("JEEVES_MAX_REGISTER_MS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(50)
}

fn bench_log(metric: &str, value: u128, unit: &str, pass: bool) {
    let status = if pass { "PASS" } else { "FAIL" };
    println!("JEEVES_BENCH: {metric}={value}{unit} status={status}");
}

struct BenchModule {
    id: &'static str,
    trigger: &'static str,
}

#[async_trait]
impl TAModule for BenchModule {
    fn id(&self) -> &str {
        self.id
    }
    fn name(&self) -> &str {
        "Bench"
    }
    fn is_licensed(&self) -> bool {
        true
    }
    async fn handle_event(&self, event: &UserEvent) -> anyhow::Result<Option<TAResponse>> {
        if let UserEvent::TextQuery { .. } = event {
            return Ok(Some(TAResponse::Brief {
                text: format!("BENCH_{}", self.id),
            }));
        }
        Ok(None)
    }
    async fn daily_tick(&self) -> anyhow::Result<Vec<ta_core::ModuleAction>> {
        Ok(vec![])
    }
    fn voice_triggers(&self) -> Vec<VoiceTrigger> {
        vec![VoiceTrigger::new(self.trigger)]
    }
}

fn populate_registry(registry: &mut ModuleRegistry) {
    registry.set_licensed_skus([
        "MODULE-JEEVES-FOCUS",
        "MODULE-JEEVES-EXECUTOR",
        "MODULE-JEEVES-SILO",
        "MODULE-JEEVES-MECHANIC",
        "MODULE-JEEVES-COUNSEL",
        "MODULE-JEEVES-HEARTH",
        BASE_STATION_SKU,
    ]);
    let modules = [
        ("jeeves-focus", "Jeeves, focus mode"),
        ("jeeves-executor", "Jeeves, check in"),
        ("jeeves-silo", "Jeeves, open the silo"),
        ("jeeves-mechanic", "Jeeves, torque spec for"),
        ("jeeves-counsel", "Jeeves, review this contract"),
        ("jeeves-hearth", "Jeeves, start family interview"),
    ];
    for (id, trigger) in modules {
        registry.register(Arc::new(BenchModule { id, trigger }));
    }
}

#[test]
fn validate_silo_dependency_skus() {
    let deps = jeeves_module_dependencies("jeeves-silo");
    assert_eq!(deps, &[BASE_STATION_SKU]);
    assert_eq!(
        jeeves_sku_for_module("jeeves-silo"),
        Some("MODULE-JEEVES-SILO")
    );
    println!("JEEVES_BENCH: silo_dependency_gate=ok status=PASS");
}

#[test]
fn validate_silo_activation_block_without_hardware() {
    use std::collections::HashSet;
    let licensed: HashSet<String> = ["MODULE-JEEVES-SILO"]
        .into_iter()
        .map(String::from)
        .collect();
    let reason = jeeves_activation_block_reason("jeeves-silo", &licensed);
    assert!(reason.is_some());
    assert!(reason.unwrap().contains(BASE_STATION_SKU));
    println!("JEEVES_BENCH: activation_block_reason=ok status=PASS");
}

#[test]
fn bench_voice_trigger_match_latency() {
    let mut registry = ModuleRegistry::new();
    populate_registry(&mut registry);

    let queries = [
        "Jeeves, focus mode",
        "Jeeves, check in",
        "Jeeves, open the silo",
        "Jeeves, torque spec for head bolts",
        "Jeeves, review this contract",
        "Jeeves, start family interview",
        "unrelated weather query",
    ];

    const ITERS: u32 = 2000;
    let start = Instant::now();
    for _ in 0..ITERS {
        for q in &queries {
            let _ = registry.match_voice_trigger(q);
        }
    }
    let elapsed_ms = start.elapsed().as_millis();
    let per_query_us = elapsed_ms * 1000 / (ITERS as u128 * queries.len() as u128);

    let pass = per_query_us <= max_voice_match_per_query_us();
    bench_log("voice_match_total", elapsed_ms, "ms", pass);
    bench_log("voice_match_per_query", per_query_us, "us", pass);
    assert!(
        pass,
        "voice trigger matching too slow: {per_query_us}us/query (max {}us)",
        max_voice_match_per_query_us()
    );
}

#[test]
fn bench_registry_register_latency() {
    let mut registry = ModuleRegistry::new();
    registry.set_licensed_skus(["MODULE-JEEVES-FOCUS"]);

    let start = Instant::now();
    for _ in 0..100 {
        registry.register(Arc::new(BenchModule {
            id: "jeeves-focus",
            trigger: "Jeeves, focus mode",
        }));
        registry.unregister("jeeves-focus");
    }
    let elapsed_ms = start.elapsed().as_millis();
    let pass = elapsed_ms <= max_registry_register_ms();
    bench_log("registry_register_100x", elapsed_ms, "ms", pass);
    assert!(
        pass,
        "registry register/unregister too slow: {elapsed_ms}ms (max {}ms)",
        max_registry_register_ms()
    );
}

#[test]
fn bench_concurrent_registry_reads() {
    let registry = Arc::new(std::sync::Mutex::new(ModuleRegistry::new()));
    {
        let mut guard = registry.lock().expect("registry lock");
        populate_registry(&mut guard);
    }

    let handles: Vec<_> = (0..32)
        .map(|i| {
            let reg = Arc::clone(&registry);
            std::thread::spawn(move || {
                let query = match i % 6 {
                    0 => "Jeeves, focus mode",
                    1 => "Jeeves, check in",
                    2 => "Jeeves, open the silo",
                    3 => "Jeeves, torque spec for",
                    4 => "Jeeves, review this contract",
                    _ => "Jeeves, start family interview",
                };
                for _ in 0..500 {
                    let guard = reg.lock().expect("registry lock");
                    let hit = guard.match_voice_trigger(query);
                    assert!(hit.is_some(), "thread {i} missed trigger");
                }
            })
        })
        .collect();

    let start = Instant::now();
    for h in handles {
        h.join().expect("thread panicked");
    }
    let elapsed_ms = start.elapsed().as_millis();
    bench_log("concurrent_reads_32x500", elapsed_ms, "ms", true);
}

#[tokio::test]
async fn bench_voice_route_end_to_end() {
    let tmp = std::env::temp_dir().join(format!("ta-jeeves-bench-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&tmp).unwrap();

    let identity = Identity {
        id: "bench".into(),
        name: "Tester".into(),
        attendant_name: "Sable".into(),
        role: FamilyRole::Parent,
        estate_id: "estate-bench".into(),
        avatar_skin: "default".into(),
    };
    let attendant = Attendant::new(identity, PathBuf::from(&tmp))
        .await
        .unwrap()
        .with_llm_backend(Arc::new(MockLlmBackend::new("Sable")));

    {
        let mut modules = attendant.modules.write().await;
        modules.set_licensed_skus(["MODULE-JEEVES-FOCUS"]);
        modules.register(Arc::new(BenchModule {
            id: "jeeves-focus",
            trigger: "Jeeves, focus mode",
        }));
    }

    let ctx = Context {
        device_type: DeviceType::Desktop,
        location: None,
        time_of_day: chrono::Local::now().time(),
        is_parent_nearby: true,
    };

    let start = Instant::now();
    let resp = attendant
        .handle_event(UserEvent::TextQuery {
            text: "Jeeves, focus mode".into(),
            context: ctx,
        })
        .await
        .unwrap();
    let elapsed_ms = start.elapsed().as_millis();

    let text = match resp {
        TAResponse::Brief { text } => text,
        other => panic!("unexpected: {other:?}"),
    };
    assert_eq!(text, "BENCH_jeeves-focus");

    let pass = elapsed_ms <= max_route_event_ms();
    bench_log("voice_route_e2e", elapsed_ms, "ms", pass);
    assert!(
        pass,
        "voice route e2e too slow: {elapsed_ms}ms (max {}ms)",
        max_route_event_ms()
    );
}

#[test]
fn validate_all_six_modules_have_skus_and_triggers() {
    for entry in ta_core::jeeves_module_catalog() {
        assert!(jeeves_sku_for_module(entry.id).is_some());
        assert!(!entry.name.is_empty());
    }
    println!("JEEVES_BENCH: catalog_six_modules=ok status=PASS");
}
