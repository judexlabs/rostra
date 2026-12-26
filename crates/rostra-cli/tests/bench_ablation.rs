use std::path::PathBuf;
use std::process::Command;

use rostra_cli::commands::bench::{BenchAblationReport, run_benchmark_suite};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap_or_else(|e| panic!("repo root canonicalize failed: {e}"))
}

fn rostra_bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_rostra"))
}

#[test]
fn offline_benchmark_suite_and_ablation_trace_meet_thresholds() {
    let root = repo_root();
    let suite_path = root.join("benchmarks/suite.json");
    let trace_path = root.join("benchmarks/fixtures/ablation_trace.jsonl");

    // Verify direct library contract.
    let lib_report = run_benchmark_suite(&suite_path, Some(&trace_path))
        .unwrap_or_else(|e| panic!("run_benchmark_suite failed: {e}"));
    assert_eq!(lib_report.task_count, 12);

    // Verify CLI contract: `rostra bench benchmarks/suite.json --ablation benchmarks/fixtures/ablation_trace.jsonl`.
    let output = rostra_bin()
        .current_dir(&root)
        .args([
            "bench",
            "benchmarks/suite.json",
            "--ablation",
            "benchmarks/fixtures/ablation_trace.jsonl",
        ])
        .output()
        .unwrap_or_else(|e| panic!("failed to execute rostra bench: {e}"));
    assert_eq!(
        output.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let report: BenchAblationReport = serde_json::from_slice(&output.stdout).unwrap_or_else(|e| {
        panic!(
            "invalid benchmark JSON output: {e}\nstdout: {}",
            String::from_utf8_lossy(&output.stdout)
        )
    });

    assert_eq!(report.task_count, 12, "expected all 12 L1-L4 tasks");
    assert_eq!(report.tasks.len(), 12, "expected 12 evaluated task entries");

    // L1: watertight manifold rate == 1.0
    assert!(
        (report.watertight_rate - 1.0).abs() < 1e-6,
        "expected L1 watertight rate 1.0, got {}",
        report.watertight_rate
    );

    // L2: actor identity lock pass rate == 1.0
    assert!(
        (report.identity_lock_rate - 1.0).abs() < 1e-6,
        "expected L2 identity lock rate 1.0, got {}",
        report.identity_lock_rate
    );

    // L3 (Review Focus #4): non-target frame BLAKE3 cache hit rate >= 0.75
    let l3_tasks: Vec<_> = report.tasks.iter().filter(|t| t.level == "l3").collect();
    assert_eq!(l3_tasks.len(), 3, "expected 3 L3 incremental edit tasks");
    for task in &l3_tasks {
        let rate = task
            .cache_hit_rate
            .unwrap_or_else(|| panic!("L3 task '{}' missing cache_hit_rate", task.id));
        let misses = task
            .cache_misses
            .unwrap_or_else(|| panic!("L3 task '{}' missing cache_misses", task.id));
        let hits = task
            .cache_hits
            .unwrap_or_else(|| panic!("L3 task '{}' missing cache_hits", task.id));
        assert!(
            misses > 0,
            "L3 task '{}' expected non-zero cache invalidation (misses > 0), got 0",
            task.id
        );
        assert_eq!(
            hits.saturating_add(misses),
            task.total_frames,
            "L3 task '{}' hits + misses must equal total_frames",
            task.id
        );
        assert!(
            rate >= 0.75,
            "L3 task '{}' cache hit rate {rate:.4} < 0.75",
            task.id
        );
    }
    assert!(
        report.l3_cache_hit_rate >= 0.75,
        "aggregate L3 cache hit rate {:.4} < 0.75",
        report.l3_cache_hit_rate
    );

    // L4: Control Pack 5-channel zero-drift parity == true and zero interpenetration across suite.
    assert!(
        report.control_pack_parity,
        "expected L4 Control Pack channel parity == true"
    );
    assert_eq!(
        report.interpenetration_rate, 0.0,
        "expected zero interpenetration rate across benchmark suite, got {}",
        report.interpenetration_rate
    );
    let l4_walk = report
        .tasks
        .iter()
        .find(|t| t.id == "l4_control_walk")
        .unwrap_or_else(|| panic!("missing l4_control_walk task in benchmark report"));
    assert_eq!(
        l4_walk.interpenetration_events, 0,
        "expected l4_control_walk interpenetration_events == 0, got {}",
        l4_walk.interpenetration_events
    );
    assert_eq!(
        l4_walk.gate_errors, 0,
        "expected l4_control_walk gate_errors == 0, got {}",
        l4_walk.gate_errors
    );

    // Ablation delta: gate enabled reduces penetration and token usage.
    let ablation = report
        .ablation
        .as_ref()
        .unwrap_or_else(|| panic!("missing ablation report"));
    assert_eq!(ablation.gate_off.tasks, 12);
    assert_eq!(ablation.gate_on.tasks, 12);
    assert!(
        ablation.interpenetration_delta < 0.0,
        "expected lower interpenetration with gate enabled, delta={}",
        ablation.interpenetration_delta
    );
    assert!(
        ablation.token_delta < 0,
        "expected lower token usage with gate enabled, delta={}",
        ablation.token_delta
    );
    assert!(
        ablation.watertight_delta > 0.0,
        "expected improved watertight rate with gate enabled, delta={}",
        ablation.watertight_delta
    );
}

#[test]
fn ablation_scorer_rejects_malformed_jsonl_trace() {
    let root = repo_root();
    let suite_path = root.join("benchmarks/suite.json");
    let bad_dir = std::env::temp_dir().join(format!("rostra-bad-trace-{}", std::process::id()));
    std::fs::create_dir_all(&bad_dir).unwrap_or_else(|e| panic!("mkdir failed: {e}"));
    let bad_trace = bad_dir.join("bad.jsonl");
    std::fs::write(&bad_trace, "{not-valid-json\n")
        .unwrap_or_else(|e| panic!("write bad trace failed: {e}"));

    let res = run_benchmark_suite(&suite_path, Some(&bad_trace));
    let _ignored = std::fs::remove_dir_all(&bad_dir);
    assert!(res.is_err(), "expected malformed JSONL trace to fail");
}
