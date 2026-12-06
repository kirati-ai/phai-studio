//! Chart: two hours of wind, a point a minute - its direction, which goes round (Wrap 360), and its
//! speed on a set axis (YMin, YMax, YStep, a title and a limit line); each series its own mark, the legend beside.
//! The wind is made up here; a real program adds what its sensors read.

use crate::chart_history_demo_ui::{ChartHistoryDemoEvents, ChartHistoryDemoUi};

/// One sensor: where its wind is now, and its last five minutes for the means.
#[derive(Default)]
struct Sensor {
    toward: f64,
    speed: f64,
    last: Vec<(f64, f64)>,
}

pub struct ChartHistoryDemo {
    minute: u32,
    seed: u32,
    sensors: [Sensor; 2],
}

impl Default for ChartHistoryDemo {
    fn default() -> Self {
        // the wind round north, so its direction crosses 0 and 360 again and again
        ChartHistoryDemo { minute: 11 * 60, seed: 7, sensors: [Sensor { toward: 8.0, speed: 5.5, ..Default::default() }, Sensor { toward: 24.0, speed: 4.5, ..Default::default() }] }
    }
}

impl ChartHistoryDemo {
    /// A step, -1.0 to 1.0 - made up, for the example.
    fn wobble(&mut self) -> f64 {
        self.seed = self.seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        ((self.seed >> 16) % 2001) as f64 / 1000.0 - 1.0
    }

    /// One minute more: each sensor's direction and speed now, and their means over five minutes.
    fn next(&mut self) -> (String, [f64; 4], [f64; 4]) {
        let mut dir = [0.0; 4];
        let mut spd = [0.0; 4];
        for k in 0..2 {
            let (drift, gust, turn, blow) = (self.wobble(), self.wobble(), self.wobble(), self.wobble());
            let s = &mut self.sensors[k];
            s.toward = (s.toward + drift * 6.0).clamp(-40.0, 50.0);
            s.speed = (s.speed + gust * 0.6).clamp(2.5, 9.0);
            let now_dir = (s.toward + turn * 25.0).rem_euclid(360.0);
            let now_spd = (s.speed + blow * 2.5).max(0.0);
            s.last.push((now_dir, now_spd));
            if s.last.len() > 5 {
                s.last.remove(0);
            }
            // a direction's mean goes round too: 350 and 10 mean 0, not 180
            let (x, y) = s.last.iter().fold((0.0, 0.0), |(x, y), (d, _)| (x + d.to_radians().sin(), y + d.to_radians().cos()));
            dir[k * 2] = now_dir;
            dir[k * 2 + 1] = x.atan2(y).to_degrees().rem_euclid(360.0);
            spd[k * 2] = now_spd;
            spd[k * 2 + 1] = s.last.iter().map(|(_, v)| v).sum::<f64>() / s.last.len() as f64;
        }
        let m = self.minute % (24 * 60);
        self.minute += 1;
        (format!("{:02}:{:02}", m / 60, m % 60), dir, spd)
    }
}

impl ChartHistoryDemoEvents for ChartHistoryDemo {
    fn loaded(&mut self, ui: &ChartHistoryDemoUi) {
        // two hours already there, as a program would read them back when it starts
        for _ in 0..120 {
            self.clock_ticked(ui);
        }
    }

    // help: live
    fn clock_ticked(&mut self, ui: &ChartHistoryDemoUi) {
        // A minute a second here; MaxPoints (120) keeps the last two hours.
        let (time, dir, spd) = self.next();
        ui.direction.add_point(&time, &dir);
        ui.speed.add_point(&time, &spd);
    }
    // help: end

    fn start_stop_clicked(&mut self, ui: &ChartHistoryDemoUi) {
        if ui.clock.enabled() {
            ui.clock.stop();
            ui.start_stop.set_text("Start");
        } else {
            ui.clock.start();
            ui.start_stop.set_text("Stop");
        }
    }
}
