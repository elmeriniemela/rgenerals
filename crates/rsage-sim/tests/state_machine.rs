use rsage_sim::state_machine::{Bindings, Definition, Machine, Transition};
use serde_json::{Value, json};

struct Script {
    enters: Vec<(u32, i32)>,
    updates: Vec<(u32, i32)>,
    conditions: u32,
    calls: Vec<Vec<u32>>,
}
impl Bindings for Script {
    fn enter(&mut self, state: u32) -> i32 {
        self.calls.push(vec![1, state]);
        self.enters.iter().find(|(id, _)| *id == state).unwrap().1
    }
    fn update(&mut self, state: u32) -> i32 {
        self.calls.push(vec![2, state]);
        self.updates.iter().find(|(id, _)| *id == state).unwrap().1
    }
    fn exit(&mut self, state: u32) {
        self.calls.push(vec![3, state]);
    }
    fn condition(&mut self, state: u32, condition: u32) -> bool {
        self.calls.push(vec![4, state, condition]);
        self.conditions & (1 << condition) != 0
    }
}
fn report(machine: &Machine, b: &mut Script, result: i32) -> Value {
    let state = machine.snapshot();
    json!({"result": result, "current":state.current,"sleep_till":state.sleep_till,"calls":std::mem::take(&mut b.calls)})
}
#[test]
fn original_methods_match_callbacks_sleep_conditions_terminal_exits_and_cycle_guard() {
    let vectors: Value = serde_json::from_str(include_str!(
        "../../../tools/reference/state_machine_vectors.json"
    ))
    .unwrap();
    for c in vectors["cases"].as_array().unwrap() {
        let rows = c["definitions"].as_array().unwrap();
        let mut definitions = vec![];
        let mut b = Script {
            enters: vec![],
            updates: vec![],
            conditions: 0,
            calls: vec![],
        };
        for row in rows {
            let id = row[0].as_u64().unwrap() as u32;
            definitions.push(Definition {
                id,
                success: row[1].as_u64().unwrap() as u32,
                failure: row[2].as_u64().unwrap() as u32,
                transitions: row[4]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|t| Transition {
                        condition: t[0].as_u64().unwrap() as u32,
                        destination: t[1].as_u64().unwrap() as u32,
                    })
                    .collect(),
            });
            b.enters.push((id, row[3].as_i64().unwrap() as i32));
        }
        let mut machine = Machine::new(definitions).unwrap();
        let result = machine.initialize(0, &mut b);
        let mut actual = vec![report(&machine, &mut b, result)];
        for step in c["steps"].as_array().unwrap() {
            b.conditions = step[1].as_u64().unwrap() as u32;
            b.updates = rows
                .iter()
                .zip(step[2].as_array().unwrap())
                .map(|(r, v)| (r[0].as_u64().unwrap() as u32, v.as_i64().unwrap() as i32))
                .collect();
            let result = machine.update(step[0].as_u64().unwrap() as u32, &mut b);
            actual.push(report(&machine, &mut b, result));
        }
        assert_eq!(json!(actual), c["expected"], "{}", c["name"]);
    }
}
