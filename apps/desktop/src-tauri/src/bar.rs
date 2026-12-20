use serde::Deserialize;
use std::sync::atomic::{AtomicU64, Ordering};
use tauri::{PhysicalPosition, PhysicalSize, WebviewWindow};

/// 窗口与屏幕边缘之间留的空隙，单位逻辑像素。
///
/// 胶囊自身左边还留了 8 的边距，所以窗口离屏幕边 8 时，看着正好。
const EDGE_GAP: f64 = 8.0;

/// 前端还没量出内容宽度之前，先用这个撑住窗口。
const FALLBACK_LENGTH: f64 = 420.0;

/// 浮条内容的最小长度，防止语言文件出问题把窗口压成一条缝。
const MIN_LENGTH: f64 = 200.0;

/// 前端量好的内容宽度，横态用它当宽、侧态用它当高。
///
/// 之所以放在 Rust：托盘与热键唤出浮条时，得在显示之前就把尺寸摆对，
/// 那时再去问前端已经晚了。存 f64 的位模式，省一把锁。
static CONTENT_LENGTH: AtomicU64 = AtomicU64::new(0);

/// 浮条的三种形态。点态贴在右缘待命，横态是主形态，侧态用于贴边时的竖向摆放。
#[derive(Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum BarState {
    Dot,
    Bar,
    Side,
}

impl BarState {
    /// 每种形态的窗口尺寸：长的那个维度跟内容走，单位逻辑像素。
    fn size(self, content: f64) -> (f64, f64) {
        let length = content.max(MIN_LENGTH);

        match self {
            Self::Dot => (28.0, 28.0),
            Self::Bar => (length, 56.0),
            Self::Side => (56.0, length),
        }
    }
}

/// 记下前端量出的内容宽度。
pub fn remember(content: f64) {
    CONTENT_LENGTH.store(content.to_bits(), Ordering::Relaxed);
}

/// 取已记下的内容宽度，没记过就用兜底值。
pub fn content() -> f64 {
    let bits = CONTENT_LENGTH.load(Ordering::Relaxed);

    if bits == 0 {
        FALLBACK_LENGTH
    } else {
        f64::from_bits(bits)
    }
}

/// 挑一块屏：跟着鼠标走。
///
/// 多屏时不能问「窗口现在在哪块屏」——窗口刚改过尺寸，
/// 位置还会被上一次的贴边结果牵着，容易跑到另一块屏上去。
/// 鼠标在哪块屏，浮条就贴哪块屏的右缘，符合直觉。
fn monitor_at(window: &WebviewWindow) -> tauri::Result<Option<tauri::Monitor>> {
    let cursor = window.cursor_position().ok();

    if let Some(point) = cursor {
        let point = (point.x.round() as i32, point.y.round() as i32);

        for monitor in window.available_monitors()? {
            let origin = monitor.position();
            let size = monitor.size();
            let inside = point.0 >= origin.x
                && point.0 < origin.x + size.width as i32
                && point.1 >= origin.y
                && point.1 < origin.y + size.height as i32;

            if inside {
                return Ok(Some(monitor));
            }
        }
    }

    window.current_monitor()
}

/// 换形态：先把窗口挪到目标屏，再按那块屏的缩放改尺寸。
///
/// 用工作区而不是整块屏幕，是为了让出任务栏的位置。
/// 尺寸按目标屏折成物理像素，两块屏缩放不同也不会算错。
pub fn apply(window: &WebviewWindow, state: BarState) -> tauri::Result<()> {
    let (width, height) = state.size(content());

    let Some(monitor) = monitor_at(window)? else {
        let scale = window.scale_factor().unwrap_or(1.0);
        window.set_size(PhysicalSize::new(
            (width * scale).round() as u32,
            (height * scale).round() as u32,
        ))?;
        return Ok(());
    };

    let area = monitor.work_area();

    // 缩放以目标屏为准：网页那边的设备像素比在换屏之后会停在上一个值，
    // 拿它折算，125% 的屏上窗口会小一号，胶囊就被挤出了窗口右缘。
    let scale = monitor.scale_factor();
    let gap = (EDGE_GAP * scale).round() as i32;
    let room = area.size.width as i32 - gap * 2;

    // 语言换成长句、或者屏本来窄，内容会比工作区还宽，窗口得卡在屏内。
    let px_width = ((width * scale).round() as i32).min(room);
    let px_height = ((height * scale).round() as i32).min(area.size.height as i32);

    let x = area.position.x + area.size.width as i32 - px_width - gap;
    let y = area.position.y + (area.size.height as i32 - px_height) / 2;

    // 先挪位置再改尺寸，尺寸一律按目标屏的缩放折成物理像素。
    // 两块屏缩放不同时，若先改尺寸，换算用的是旧屏的比例，窗口就会比内容宽出一截。
    window.set_position(PhysicalPosition::new(x, y))?;
    window.set_size(PhysicalSize::new(px_width as u32, px_height as u32))?;

    Ok(())
}