//! Plot geometry and rendering for a single metric.
use super::values::format_metric_value;
use super::{canvas, theme, Color, Parent, Point, StatsMetric, INK, MUTED};

pub(super) const CHART_PLOT_LEFT: f32 = 48.0;
pub(super) const CHART_PLOT_RIGHT: f32 = 14.0;
const CHART_PLOT_TOP: f32 = 26.0;
const CHART_PLOT_BOTTOM: f32 = 26.0;

fn smooth_metric_path(points: &[Point], ground: Option<f32>) -> canvas::Path {
    let n = points.len();
    let mut slopes = vec![0.0f32; n.saturating_sub(1)];
    for k in 0..n.saturating_sub(1) {
        let dx = points[k + 1].x - points[k].x;
        slopes[k] = if dx.abs() < 0.001 {
            0.0
        } else {
            (points[k + 1].y - points[k].y) / dx
        };
    }
    let mut tangents = vec![0.0f32; n];
    if n >= 2 {
        tangents[0] = slopes[0];
        tangents[n - 1] = slopes[n - 2];
    }
    for k in 1..n.saturating_sub(1) {
        tangents[k] = if slopes[k - 1] * slopes[k] <= 0.0 {
            0.0
        } else {
            (slopes[k - 1] + slopes[k]) * 0.5
        };
    }
    for k in 0..n.saturating_sub(1) {
        if slopes[k] == 0.0 {
            tangents[k] = 0.0;
            tangents[k + 1] = 0.0;
            continue;
        }
        let a = tangents[k] / slopes[k];
        let b = tangents[k + 1] / slopes[k];
        let h = a * a + b * b;
        if h > 9.0 {
            let t = 3.0 / h.sqrt();
            tangents[k] = t * a * slopes[k];
            tangents[k + 1] = t * b * slopes[k];
        }
    }
    canvas::Path::new(|b| {
        if let Some(ground) = ground {
            b.move_to(Point::new(points[0].x, ground));
            b.line_to(points[0]);
        } else {
            b.move_to(points[0]);
        }
        for k in 0..n.saturating_sub(1) {
            let dx = (points[k + 1].x - points[k].x) / 3.0;
            let c1 = Point::new(points[k].x + dx, points[k].y + tangents[k] * dx);
            let c2 = Point::new(points[k + 1].x - dx, points[k + 1].y - tangents[k + 1] * dx);
            b.bezier_curve_to(c1, c2, points[k + 1]);
        }
        if let Some(ground) = ground {
            b.line_to(Point::new(points[n - 1].x, ground));
            b.close();
        }
    })
}

fn nice_chart_bounds(metric: StatsMetric, raw_min: f64, raw_max: f64) -> (f64, f64) {
    match metric {
        StatsMetric::Accuracy => {
            let low = (raw_min - 2.0).floor().max(0.0);
            let high = if raw_max >= 98.0 {
                100.0
            } else {
                (raw_max + 2.0).ceil().min(100.0)
            };
            (low.min(high - 4.0).max(0.0), high)
        }
        StatsMetric::Score => {
            let span = (raw_max - raw_min).max(10_000.0);
            let low = if raw_min < span * 0.35 {
                0.0
            } else {
                (raw_min - span * 0.08).max(0.0)
            };
            let high = raw_max + span * 0.08;
            (low, high)
        }
        StatsMetric::Combo => {
            let span = (raw_max - raw_min).max(50.0);
            let low = if raw_min < span * 0.35 {
                0.0
            } else {
                (raw_min - span * 0.1).max(0.0)
            };
            (low, raw_max + span * 0.1)
        }
        StatsMetric::Misses => {
            let span = (raw_max - raw_min).max(4.0);
            (0.0, raw_max.max(4.0) + span * 0.1)
        }
    }
}

pub(super) struct MetricChart {
    pub points: Vec<[Option<f64>; 2]>,
    pub metric: StatsMetric,
    pub colours: [Color; 2],
    pub alpha: f32,
}

impl canvas::Program<Parent> for MetricChart {
    type State = ();
    fn draw(
        &self,
        _: &(),
        renderer: &iced::Renderer,
        _: &iced::Theme,
        bounds: iced::Rectangle,
        _: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut values = self.points.iter().flatten().flatten().copied();
        let Some(first) = values.next() else {
            return vec![];
        };
        let (raw_min, raw_max) = values.fold((first, first), |(min, max), value| (min.min(value), max.max(value)));
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let (min, max) = nice_chart_bounds(self.metric, raw_min, raw_max);
        let span = (max - min).max(1e-6) as f32;
        let plot_left = CHART_PLOT_LEFT.min(bounds.width * 0.2);
        let plot_right = (bounds.width - CHART_PLOT_RIGHT).max(plot_left + 10.0);
        let plot_w = plot_right - plot_left;
        let top_y = CHART_PLOT_TOP;
        let ground = (bounds.height - CHART_PLOT_BOTTOM).max(top_y + 20.0);
        let plot_h = ground - top_y;
        let step = plot_w / self.points.len().max(1) as f32;
        let y = |v: f64| ground - ((v - min) as f32 / span).clamp(0.0, 1.0) * plot_h;

        for i in 0..=2 {
            let frac = i as f32 / 2.0;
            let h = top_y + plot_h * frac;
            frame.stroke(
                &canvas::Path::line(Point::new(plot_left, h), Point::new(plot_right, h)),
                canvas::Stroke::default().with_color(Color {
                    a: 0.045 * self.alpha,
                    ..INK
                }),
            );
            let tick_val = max - (max - min) * f64::from(frac);
            frame.fill_text(canvas::Text {
                content: format_metric_value(self.metric, tick_val),
                position: Point::new(plot_left - 8.0, h),
                color: Color {
                    a: 0.45 * self.alpha,
                    ..MUTED
                },
                size: 10.5.into(),
                font: theme::SANS,
                align_x: iced::alignment::Horizontal::Right.into(),
                align_y: iced::alignment::Vertical::Center,
                ..Default::default()
            });
        }

        let mut seg = Vec::with_capacity(self.points.len());
        for side in 0..2 {
            let col = self.colours[side];
            let colour = Color { a: self.alpha, ..col };
            let shade = canvas::gradient::Linear::new(Point::new(0.0, top_y), Point::new(0.0, ground))
                .add_stop(
                    0.0,
                    Color {
                        a: 0.16 * self.alpha,
                        ..col
                    },
                )
                .add_stop(1.0, Color { a: 0.0, ..col });
            seg.clear();
            let flush = |frame: &mut canvas::Frame, seg: &[(Point, f64, f32)]| {
                let line_pts: Vec<Point> = seg.iter().map(|(p, _, _)| *p).collect();
                if line_pts.len() >= 2 {
                    frame.fill(
                        &smooth_metric_path(&line_pts, Some(ground)),
                        canvas::Fill {
                            style: canvas::Style::Gradient(shade.into()),
                            ..canvas::Fill::default()
                        },
                    );
                    frame.stroke(
                        &smooth_metric_path(&line_pts, None),
                        canvas::Stroke::default()
                            .with_color(colour)
                            .with_width(2.6)
                            .with_line_join(canvas::LineJoin::Round)
                            .with_line_cap(canvas::LineCap::Round),
                    );
                }
                for &(point, val, label_y) in seg {
                    frame.fill(
                        &canvas::Path::circle(point, 6.0),
                        Color {
                            a: 0.22 * self.alpha,
                            ..col
                        },
                    );
                    frame.fill(&canvas::Path::circle(point, 3.6), colour);
                    frame.fill(
                        &canvas::Path::circle(point, 1.4),
                        Color {
                            a: 0.85 * self.alpha,
                            ..INK
                        },
                    );
                    frame.fill_text(canvas::Text {
                        content: format_metric_value(self.metric, val),
                        position: Point::new(point.x, label_y),
                        color: colour,
                        size: 12.0.into(),
                        font: theme::SANS_SEMI,
                        align_x: iced::alignment::Horizontal::Center.into(),
                        align_y: iced::alignment::Vertical::Center,
                        ..Default::default()
                    });
                }
            };
            for (at, scores) in self.points.iter().enumerate() {
                if let Some(v) = scores[side] {
                    let point = Point::new(plot_left + (at as f32 + 0.5) * step, y(v));
                    // Labels go outside the pair. A tie puts the first player
                    // above the line and the second below, 30 px apart.
                    let upper = usize::from(matches!(*scores, [Some(a), Some(b)] if b > a));
                    let label = point.y + if upper == side { -15. } else { 15. };
                    seg.push((point, v, label.clamp(10., (bounds.height - 10.).max(10.))));
                } else if !seg.is_empty() {
                    flush(&mut frame, &seg);
                    seg.clear();
                }
            }
            if !seg.is_empty() {
                flush(&mut frame, &seg);
            }
        }
        vec![frame.into_geometry()]
    }
}
