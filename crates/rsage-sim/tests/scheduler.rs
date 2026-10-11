use rsage_sim::scheduler::{Phase, Scheduler};
use serde_json::{Value, json};

#[test]
fn original_heap_and_wake_methods_match_order_indices_priorities_and_delays() {
    let vectors: Value = serde_json::from_str(include_str!(
        "../../../tools/reference/scheduler_vectors.json"
    ))
    .unwrap();
    for case in vectors["cases"].as_array().unwrap() {
        let mut scheduler = Scheduler::default();
        for phase in case["phases"].as_array().unwrap() {
            scheduler.create(match phase.as_u64().unwrap() {
                0 => Phase::Initial,
                1 => Phase::Physics,
                2 => Phase::Normal,
                3 => Phase::Final,
                _ => unreachable!(),
            });
        }
        let mut actual = vec![];
        for step in case["steps"].as_array().unwrap() {
            let op = step[0].as_u64().unwrap();
            let now = step[1].as_u64().unwrap() as u32;
            let id = step[2].as_u64().unwrap() as usize;
            let value = step[3].as_u64().unwrap() as u32;
            let mut result = None;
            match op {
                0 => scheduler.register(id, now),
                1 => scheduler.awaken(id, now, value),
                2 => scheduler.remove(id),
                3 => result = scheduler.pop(),
                4 => result = scheduler.begin_due(now),
                5 => scheduler.finish_update(now, value as i32),
                6 => scheduler.remake(),
                7 => scheduler.set_wake_delay(id, now, value),
                8 => scheduler.wake_ai(id, now),
                _ => unreachable!(),
            }
            actual.push(json!({
                "result":result.map_or(-1, |v| v as i32),
                "heap":scheduler.heap(),"current":scheduler.current(),
                "modules":scheduler.modules().iter().enumerate().map(|(id,m)|
                    [i64::from(m.priority()),m.index().map_or(-1, |i| i as i64),i64::from(scheduler.wake_delay(id,now))]
                ).collect::<Vec<_>>()
            }));
        }
        assert_eq!(json!(actual), case["expected"], "{}", case["name"]);
    }
}
