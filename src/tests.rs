use super::*;
#[test]
fn desktop_bounds() {
    assert_eq!(
        desktop(
            [
                Rect::new(-1440, 0, 1440, 2560),
                Rect::new(0, -100, 3840, 2160)
            ]
            .into_iter()
        ),
        Some(Rect::new(-1440, -100, 5280, 2660))
    );
}
#[test]
fn portrait_outputs() {
    for transform in [1, 3] {
        assert_eq!(oriented_size(2560, 1440, transform).unwrap(), (1440, 2560));
    }
    assert_eq!(oriented_size(3840, 2160, 0).unwrap(), (3840, 2160));
}
#[test]
fn click_and_drag() {
    let top = Rect::new(20, 20, 30, 30);
    let boxes = [top, Rect::new(0, 0, 100, 100)];
    assert_eq!(
        select("region", (21, 21), Some((20, 20)), &boxes, 3),
        Some(top)
    );
    assert_eq!(
        select("region", (21, 21), Some((40, 50)), &boxes, 3),
        Some(Rect::new(21, 21, 19, 29))
    );
    assert_eq!(
        select("window", (21, 21), Some((40, 50)), &boxes, 3),
        Some(top)
    );
    assert_eq!(select("area", (21, 21), None, &[], 3), None);
}
#[test]
fn span_negative_origin() {
    let s = select("area", (-50, 20), Some((30, 100)), &[], 3).unwrap();
    assert_eq!(
        s.clip(Rect::new(-100, 0, 100, 100)),
        Some(Rect::new(-50, 20, 50, 80))
    );
    assert_eq!(
        s.clip(Rect::new(0, 0, 100, 100)),
        Some(Rect::new(0, 20, 30, 80))
    );
    assert_eq!(s.clip(Rect::new(30, 0, 100, 100)), None);
}
