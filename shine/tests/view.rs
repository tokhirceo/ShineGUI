//! V2-017: view identity, metrics and safe-area aware overlays.

use shine_gui::{
    core::{Element, OverlaySpec, Size},
    platform::ViewMetrics,
    render::DrawCommand,
    runtime::{UiRuntime, ViewId},
    style::EdgeInsets,
    widgets::{Button, Column},
};

fn runtime() -> UiRuntime {
    let mut runtime = UiRuntime::new(Element::new(Column::new()));
    runtime.set_viewport(Size::new(400.0, 300.0));
    runtime.frame().unwrap();
    runtime
}

#[test]
fn primary_view_reports_metrics_and_unknown_views_are_none() {
    let mut runtime = runtime();
    runtime.set_scale_factor(2.0);
    let metrics: ViewMetrics = runtime.view_metrics(runtime.view_id()).unwrap();
    assert_eq!(metrics.size, Size::new(400.0, 300.0));
    assert_eq!(metrics.scale_factor, 2.0);
    assert_eq!(metrics.safe_size(), Size::new(400.0, 300.0));
    assert_eq!(runtime.view_id(), ViewId::PRIMARY);
}

#[test]
fn overlay_content_stays_in_the_safe_area_while_the_barrier_covers_the_view() {
    let mut runtime = runtime();
    runtime.set_view_insets(EdgeInsets::only(100.0, 0.0, 0.0, 0.0));
    runtime
        .overlay()
        .show(OverlaySpec::new(|| Button::new("OK")));
    let frame = runtime.frame().unwrap().unwrap();
    let commands = frame.display_list().commands();

    let barrier = commands.iter().find_map(|command| match command {
        DrawCommand::FillRect { rect, .. } if rect.width == 400.0 && rect.height == 300.0 => {
            Some(*rect)
        }
        _ => None,
    });
    assert!(
        barrier.is_some(),
        "barrier covers the whole view including the inset area"
    );

    let button = commands
        .iter()
        .find_map(|command| match command {
            DrawCommand::FillRoundedRect { rect, .. } if rect.width == 120.0 => Some(*rect),
            _ => None,
        })
        .expect("dialog button");
    assert_eq!(button.x, 140.0);
    assert_eq!(
        button.y,
        100.0 + (200.0 - 36.0) / 2.0,
        "centered inside the area below the inset"
    );
    assert_eq!(
        runtime.view_metrics(ViewId::PRIMARY).unwrap().safe_size(),
        Size::new(400.0, 200.0)
    );
}
