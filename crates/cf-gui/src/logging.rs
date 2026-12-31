use eframe::egui::Context;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use tracing::field::{Field, Visit};
use tracing::{Event, Level, Subscriber};
use tracing_subscriber::layer::{Context as LayerContext, Layer};

const MAX_LINES: usize = 4000;

#[derive(Debug, Clone)]
pub struct LogLine {
    pub seq: u64,
    pub time: String,
    pub level: String,
    pub target: String,
    pub message: String,
}

#[derive(Default)]
struct LogInner {
    lines: VecDeque<LogLine>,
    next_seq: u64,
    ctx: Option<Context>,
}

/// Thread-safe ring buffer of formatted log lines shared between the tracing
/// subscriber and the GUI.
#[derive(Clone, Default)]
pub struct LogBuffer {
    inner: Arc<Mutex<LogInner>>,
}

impl LogBuffer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn attach_ctx(&self, ctx: Context) {
        if let Ok(mut g) = self.inner.lock() {
            g.ctx = Some(ctx);
        }
    }

    pub fn push(&self, level: &str, target: &str, message: String) {
        let mut g = match self.inner.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        let seq = g.next_seq;
        g.next_seq += 1;
        g.lines.push_back(LogLine {
            seq,
            time: cf_core::util::now_iso(),
            level: level.to_string(),
            target: target.to_string(),
            message,
        });
        while g.lines.len() > MAX_LINES {
            g.lines.pop_front();
        }
        if let Some(ctx) = &g.ctx {
            ctx.request_repaint();
        }
    }

    pub fn snapshot(&self) -> Vec<LogLine> {
        let g = match self.inner.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        g.lines.iter().cloned().collect()
    }

    pub fn len(&self) -> usize {
        match self.inner.lock() {
            Ok(g) => g.lines.len(),
            Err(p) => p.into_inner().lines.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn clear(&self) {
        if let Ok(mut g) = self.inner.lock() {
            g.lines.clear();
        }
    }
}

struct MessageVisitor {
    message: String,
    fields: Vec<String>,
}

impl Visit for MessageVisitor {
    fn record_str(&mut self, field: &Field, value: &str) {
        if field.name() == "message" {
            self.message.push_str(value);
        } else {
            self.fields.push(format!("{}={}", field.name(), value));
        }
    }

    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        if field.name() == "message" {
            self.message.push_str(&format!("{value:?}"));
        } else {
            self.fields.push(format!("{}={:?}", field.name(), value));
        }
    }

    fn record_i64(&mut self, field: &Field, value: i64) {
        self.record_debug(field, &value);
    }

    fn record_u64(&mut self, field: &Field, value: u64) {
        self.record_debug(field, &value);
    }

    fn record_bool(&mut self, field: &Field, value: bool) {
        self.record_debug(field, &value);
    }
}

/// Tracing layer that forwards every event into a [`LogBuffer`].
pub struct GuiLogLayer {
    buf: LogBuffer,
}

impl GuiLogLayer {
    pub fn new(buf: LogBuffer) -> Self {
        Self { buf }
    }
}

impl<S: Subscriber> Layer<S> for GuiLogLayer {
    fn on_event(&self, event: &Event<'_>, _ctx: LayerContext<'_, S>) {
        let mut v = MessageVisitor { message: String::new(), fields: Vec::new() };
        event.record(&mut v);
        let mut msg = v.message;
        if !v.fields.is_empty() {
            if !msg.is_empty() {
                msg.push(' ');
            }
            msg.push_str(&v.fields.join(" "));
        }
        let level = match *event.metadata().level() {
            Level::ERROR => "ERROR",
            Level::WARN => "WARN",
            Level::INFO => "INFO",
            Level::DEBUG => "DEBUG",
            Level::TRACE => "TRACE",
        };
        self.buf.push(level, event.metadata().target(), msg);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buffer_keeps_newest_lines_and_sequences() {
        let buf = LogBuffer::new();
        for i in 0..(MAX_LINES + 25) {
            buf.push("INFO", "test", format!("line {i}"));
        }
        assert_eq!(buf.len(), MAX_LINES);
        let snap = buf.snapshot();
        assert_eq!(snap.first().unwrap().message, "line 25");
        assert_eq!(snap.last().unwrap().message, format!("line {}", MAX_LINES + 24));
        assert!(snap.windows(2).all(|w| w[0].seq + 1 == w[1].seq));
        buf.clear();
        assert!(buf.is_empty());
    }
}
