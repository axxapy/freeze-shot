use super::Rect;
use serde_json::Value;
use std::{
    env,
    io::{self, Write},
    os::unix::net::UnixStream,
    path::PathBuf,
    time::Duration,
};

fn query(endpoint: &str) -> io::Result<Value> {
    let runtime = env::var_os("XDG_RUNTIME_DIR").ok_or(io::ErrorKind::NotFound)?;
    let instance = env::var_os("HYPRLAND_INSTANCE_SIGNATURE").ok_or(io::ErrorKind::NotFound)?;
    let socket = PathBuf::from(runtime)
        .join("hypr")
        .join(instance)
        .join(".socket.sock");
    let mut stream = UnixStream::connect(socket)?;
    stream.set_read_timeout(Some(Duration::from_secs(3)))?;
    stream.write_all(format!("j/{endpoint}").as_bytes())?;
    Ok(serde_json::from_reader(io::BufReader::new(stream))?)
}
fn key(ws: &Value) -> Option<&Value> {
    let k = if ws["address"].is_null() {
        &ws["name"]
    } else {
        &ws["address"]
    };
    (!k.is_null() && k != "").then_some(k)
}
fn rect(v: &Value) -> Option<Rect> {
    let num = |n: &Value| i32::try_from(n.as_i64()?).ok();
    let r = Rect::new(
        num(&v["at"][0])?,
        num(&v["at"][1])?,
        num(&v["size"][0])?,
        num(&v["size"][1])?,
    );
    (r.w > 0 && r.h > 0).then_some(r)
}
fn windows(monitors: &[Value], clients: &[Value]) -> Vec<Rect> {
    let visible: Vec<_> = monitors
        .iter()
        .filter_map(|m| {
            let special = &m["specialWorkspace"];
            key(if special["name"].as_str().is_some_and(|n| !n.is_empty()) {
                special
            } else {
                &m["activeWorkspace"]
            })
        })
        .collect();
    let mut clients: Vec<_> = clients
        .iter()
        .filter(|v| {
            v["mapped"] == true
                && v["hidden"] != true
                && key(&v["workspace"]).is_some_and(|k| visible.contains(&k))
        })
        .collect();
    clients.sort_by_key(|v| {
        (
            v["floating"] != true,
            v["focusHistoryID"].as_u64().unwrap_or(u64::MAX),
        )
    });
    clients.into_iter().filter_map(rect).collect()
}
pub struct Layout {
    pub monitors: Vec<Value>,
    pub boxes: Vec<Rect>,
    pub active: Option<Rect>,
}
pub fn layout(mode: &str) -> io::Result<Layout> {
    let Value::Array(monitors) = query("monitors")? else {
        return Err(io::ErrorKind::InvalidData.into());
    };
    let boxes = if matches!(mode, "region" | "window" | "smoke") {
        let clients = query("clients")?;
        windows(
            &monitors,
            clients.as_array().ok_or(io::ErrorKind::InvalidData)?,
        )
    } else {
        vec![]
    };
    let active = if mode == "active" {
        rect(&query("activewindow")?)
    } else {
        None
    };
    Ok(Layout {
        monitors,
        boxes,
        active,
    })
}
#[test]
fn topmost_per_monitor() {
    use serde_json::json;
    let monitors = [
        json!({"specialWorkspace":{"name":"special:term","address":"special:term"},"activeWorkspace":{"name":"1"}}),
        json!({"specialWorkspace":{"name":""},"activeWorkspace":{"name":"2"}}),
    ];
    let mut clients: Vec<_> = ["1", "2", "special:term", "special:other", "2", "2"]
        .iter()
        .enumerate()
        .map(|(i, n)| json!({"workspace":{"name":n},"mapped":true,"at":[i,0],"size":[50,60]}))
        .collect();
    clients[2]["floating"] = json!(true);
    clients[4]["hidden"] = json!(true);
    clients[5]["mapped"] = json!(false);
    assert_eq!(
        windows(&monitors, &clients),
        [Rect::new(2, 0, 50, 60), Rect::new(1, 0, 50, 60)]
    );
}
