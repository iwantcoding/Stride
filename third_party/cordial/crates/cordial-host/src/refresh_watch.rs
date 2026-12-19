use libadwaita::gtk;
use libadwaita::gtk::gdk;
use libadwaita::gtk::prelude::*;
use std::cell::Cell;
use std::rc::Rc;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Output {
    pub hz: f32,

    pub current: bool,
}

pub fn outputs(window: &impl IsA<gtk::Window>) -> Vec<Output> {
    let window = window.as_ref();
    let Some(display) = gdk::Display::default() else {
        return Vec::new();
    };

    let current_monitor = window
        .surface()
        .and_then(|s| display.monitor_at_surface(&s));

    let monitors = display.monitors();
    (0..monitors.n_items())
        .filter_map(|i| monitors.item(i))
        .filter_map(|obj| obj.downcast::<gdk::Monitor>().ok())
        .map(|m| {
            let hz = m.refresh_rate() as f32 / 1000.0;

            let current = current_monitor.as_ref() == Some(&m);
            Output { hz, current }
        })
        .collect()
}

struct State {
    window: gtk::Window,

    last: Rc<Cell<Option<Vec<Output>>>>,
    on_change: Rc<dyn Fn(&[Output])>,
}

impl State {
    fn recheck(&self) {
        let outs = outputs(&self.window);
        let previous = self.last.take();
        let changed = previous.as_deref() != Some(outs.as_slice());
        if changed {
            log(&outs);
            (self.on_change)(&outs);
        }
        self.last.set(Some(outs));
    }
}

fn log(outputs: &[Output]) {
    println!(
        "  shell: refresh -- {} monitor(s): {outputs:?}",
        outputs.len()
    );
}

pub fn watch(window: &impl IsA<gtk::Window>, on_change: impl Fn(&[Output]) + 'static) {
    let window = window.as_ref().clone();
    let state = Rc::new(State {
        window: window.clone(),
        last: Rc::new(Cell::new(None)),
        on_change: Rc::new(on_change),
    });

    state.recheck();

    if let Some(display) = gdk::Display::default() {
        let s = state.clone();
        display
            .monitors()
            .connect_items_changed(move |_, _, _, _| s.recheck());
    }

    hook_surface_notify(&window, &state);

    let s = state.clone();
    window.connect_realize(move |w| hook_surface_notify(w, &s));
}

fn hook_surface_notify(window: &gtk::Window, state: &Rc<State>) {
    let Some(surface) = window.surface() else {
        return;
    };
    let s = state.clone();
    surface.connect_notify_local(None, move |_, _| s.recheck());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn output_shape_matches_the_field_names_refresh_rs_uses() {
        let o = Output {
            hz: 59.94,
            current: true,
        };
        assert_eq!(o.hz, 59.94);
        assert!(o.current);
    }
}
