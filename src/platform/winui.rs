//! Přímá práce s WinUI 3 tam, kde winio nemá vlastní API.

use std::cell::{Cell, RefCell};

use send_wrapper::SendWrapper;
use vooki_core::tree::{Row, RowKind, Splice};
use windows::System::{VirtualKey, VirtualKeyModifiers};
use windows_core::{HSTRING, IInspectable, Interface};
use windows_reference::IReference;
use winio::prelude::*;
use winui3::Microsoft::UI::{
    Windowing::{AppWindowPresenter, AppWindowPresenterKind},
    Xaml::{self as MUX, Controls as MUXC, FocusState, Markup::XamlReader, Media::FontFamily},
};

use super::icons::{Icon, IconTransform, icon};
use super::{HostEvent, TreeEvent};
use vooki_core::action::Action;

pub const HAS_FULLSCREEN: bool = true;
pub const NATIVE_INPUT: bool = true;

const ICON_FONT: &str = "Segoe Fluent Icons, Segoe MDL2 Assets";
const INDENT: f64 = 16.0;

thread_local! {
    /// Presenter okna před přechodem na celou obrazovku. Drží i maximalizaci.
    static WINDOWED: RefCell<Option<AppWindowPresenter>> = const { RefCell::new(None) };
}

fn host_canvas(window: &Window) -> MUXC::Canvas {
    window.as_container().as_winui().clone()
}

fn swap_chain_panel(canvas: &Canvas) -> Result<MUXC::SwapChainPanel> {
    let widget = canvas.as_widget();
    let control = widget.as_winui().cast::<MUXC::UserControl>()?;
    control.Content()?.cast()
}

pub fn attach(
    window: &Window,
    canvas: &Canvas,
    send: impl Fn(HostEvent) + Send + Clone + 'static,
) -> Result<()> {
    let root = window.as_window().as_winui().Content()?;
    let panel = swap_chain_panel(canvas)?;

    // `SizeChanged` ve vazbách chybí a `LayoutUpdated` chodí při každé změně
    // kdekoli v okně, proto se hlásí jen skutečná změna rozměrů.
    let tx = send.clone();
    let host = SendWrapper::new(host_canvas(window));
    let last = Cell::new((0.0, 0.0));
    host_canvas(window)
        .LayoutUpdated(move |_, _| {
            let size = (host.ActualWidth()?, host.ActualHeight()?);
            if last.replace(size) != size {
                tx(HostEvent::Layout);
            }
            Ok(())
        })?
        .forget();
    let tx = send.clone();
    panel
        .CompositionScaleChanged(move |_, _| {
            tx(HostEvent::Layout);
            Ok(())
        })?
        .forget();

    // Dřív než je plátno načtené, by fokus nešel nastavit a zkratky by čekaly
    // na první kliknutí.
    let widget = canvas.as_widget();
    widget
        .as_winui()
        .Loaded(|sender, _| {
            let element = sender.ok()?.cast::<MUX::UIElement>()?;
            element.Focus(FocusState::Programmatic)?;
            Ok(())
        })?
        .forget();

    // Znaky z plátna hlásí winio samo a označí je za vyřízené, sem se dostanou
    // jen ty ze stromu, toolbaru a tlačítek.
    let tx = send.clone();
    root.CharacterReceived(move |_, args| {
        if let Some(c) = char::from_u32(args.ok()?.Character()? as u32) {
            tx(HostEvent::Char(c));
        }
        Ok(())
    })?
    .forget();
    let tx = send.clone();
    root.KeyDown(move |_, args| {
        match args.ok()?.Key()? {
            VirtualKey::F1 => tx(HostEvent::Help),
            VirtualKey::Escape => tx(HostEvent::Escape),
            _ => {}
        }
        Ok(())
    })?
    .forget();

    // Bez zachycení ukazatele by se tažení přerušilo na okraji plátna.
    panel
        .PointerPressed(|sender, args| {
            let element = sender.ok()?.cast::<MUX::UIElement>()?;
            element.CapturePointer(&args.ok()?.Pointer()?)?;
            Ok(())
        })?
        .forget();
    // Gesto přiblížení na touchpadu posílají Windows jako kolečko s Ctrl.
    panel
        .PointerWheelChanged(move |sender, args| {
            let args = args.ok()?;
            let element = sender.ok()?.cast::<MUX::UIElement>()?;
            let point = args.GetCurrentPoint(&element)?;
            let properties = point.Properties()?;
            let delta = properties.MouseWheelDelta()? as f64;
            let horizontal = properties.IsHorizontalMouseWheel()?;
            let modifiers = args.KeyModifiers()?;
            let position = point.Position()?;
            send(HostEvent::Wheel {
                dx: if horizontal { -delta } else { 0.0 },
                dy: if horizontal { 0.0 } else { delta },
                zoom: modifiers.0 & VirtualKeyModifiers::Control.0 != 0,
                at: (position.X as f64, position.Y as f64),
            });
            args.SetHandled(true)
        })?
        .forget();
    Ok(())
}

/// Skutečná plocha pod menu a toolbarem. `client_size` z winia je v okamžiku
/// jejich skrytí ještě stará.
pub fn host_size(window: &Window) -> Result<Size> {
    let canvas = host_canvas(window);
    Ok(Size::new(canvas.ActualWidth()?, canvas.ActualHeight()?))
}

pub fn scale(canvas: &Canvas) -> f64 {
    swap_chain_panel(canvas)
        .and_then(|p| p.CompositionScaleX())
        .ok()
        .filter(|s| *s > 0.0)
        .map_or(1.0, f64::from)
}

pub fn set_fullscreen(window: &Window, on: bool) -> Result<()> {
    let app_window = window.as_window().as_winui().AppWindow()?;
    if on {
        let presenter = app_window.Presenter()?;
        WINDOWED.set(Some(presenter));
        app_window.SetPresenterByKind(AppWindowPresenterKind::FullScreen)
    } else {
        match WINDOWED.take() {
            Some(presenter) => app_window.SetPresenter(&presenter),
            None => app_window.SetPresenterByKind(AppWindowPresenterKind::Overlapped),
        }
    }
}

pub fn focus(canvas: &Canvas) -> Result<()> {
    let widget = canvas.as_widget();
    widget.as_winui().Focus(FocusState::Programmatic)?;
    Ok(())
}

/// Text z winia je uvnitř složeného obsahu a čtečky obrazovky ho nevidí.
pub fn name_button(button: &mut Button, text: &str) -> Result<()> {
    let widget = button.as_widget();
    let button = widget.as_winui().cast::<MUXC::Button>()?;
    button.SetContent(&boxed(text)?)
}

pub fn decorate_menu_item(item: &impl AsMenuItem, action: Action) -> Result<()> {
    let handle = item.as_menu_item();
    // `ToggleMenuFlyoutItem` je potomek `MenuFlyoutItem`, přetypování platí pro oba.
    let item = handle.as_winui().cast::<MUXC::MenuFlyoutItem>()?;
    if let Some(shortcut) = action.shortcut() {
        item.SetKeyboardAcceleratorTextOverride(&HSTRING::from(shortcut))?;
    }
    if let Some(icon) = icon(action) {
        item.SetIcon(&font_icon(icon)?)?;
    }
    Ok(())
}

pub fn decorate_tool_button(button: &mut ToolBarButton, action: Action) -> Result<()> {
    let handle = button.as_tool_bar_item();
    let button = handle.as_winui().cast::<MUXC::AppBarButton>()?;
    button.SetLabel(&HSTRING::from(action.label()))?;
    if let Some(icon) = icon(action) {
        button.SetIcon(&font_icon(icon)?)?;
    }
    set_tooltip(&button.cast()?, action)
}

pub fn decorate_tool_check(button: &mut ToolBarCheckBox, action: Action) -> Result<()> {
    let handle = button.as_tool_bar_item();
    let button = handle.as_winui().cast::<MUXC::AppBarToggleButton>()?;
    button.SetLabel(&HSTRING::from(action.label()))?;
    if let Some(icon) = icon(action) {
        button.SetIcon(&font_icon(icon)?)?;
    }
    set_tooltip(&button.cast()?, action)
}

fn set_tooltip(element: &MUX::DependencyObject, action: Action) -> Result<()> {
    let text = match action.shortcut() {
        Some(key) => format!("{} ({key})", action.label()),
        None => action.label().to_string(),
    };
    MUXC::ToolTipService::SetToolTip(element, &boxed(&text)?)
}

fn boxed(text: &str) -> Result<IInspectable> {
    IReference::<HSTRING>::from(text).cast()
}

/// `FontIcon` ve vazbách chybí, proto vzniká z XAML.
fn font_icon(icon: Icon) -> Result<MUXC::IconElement> {
    let transform = match icon.transform {
        IconTransform::None => "",
        IconTransform::Mirror => "<ScaleTransform ScaleX=\"-1\"/>",
        IconTransform::Quarter => "<RotateTransform Angle=\"90\"/>",
    };
    let xaml = format!(
        "<FontIcon xmlns=\"http://schemas.microsoft.com/winfx/2006/xaml/presentation\" \
         Glyph=\"&#x{:X};\" FontFamily=\"{ICON_FONT}\" RenderTransformOrigin=\"0.5,0.5\">\
         <FontIcon.RenderTransform><TransformGroup>{transform}</TransformGroup>\
         </FontIcon.RenderTransform></FontIcon>",
        icon.glyph as u32
    );
    XamlReader::Load(&HSTRING::from(xaml))?.cast()
}

fn list_box(list: &ListBox) -> Result<MUXC::ListBox> {
    list.as_widget().as_winui().cast()
}

pub fn tree_attach(
    list: &ListBox,
    send: impl Fn(TreeEvent) + Send + Clone + 'static,
) -> Result<()> {
    let list = list_box(list)?;
    let tx = send.clone();
    list.DoubleTapped(move |_, _| {
        tx(TreeEvent::Toggle);
        Ok(())
    })?
    .forget();
    list.PreviewKeyDown(move |_, args| {
        let args = args.ok()?;
        let event = match args.Key()? {
            VirtualKey::Left => TreeEvent::Collapse,
            VirtualKey::Right => TreeEvent::Expand,
            VirtualKey::Enter => TreeEvent::Toggle,
            _ => return Ok(()),
        };
        send(event);
        args.SetHandled(true)
    })?
    .forget();
    Ok(())
}

pub fn tree_reset(list: &mut ListBox, rows: &[Row]) -> Result<()> {
    let items = list_box(list)?.Items()?;
    items.Clear()?;
    for row in rows {
        items.Append(&row_item(row)?)?;
    }
    Ok(())
}

pub fn tree_splice(list: &mut ListBox, rows: &[Row], change: Splice) -> Result<()> {
    let items = list_box(list)?.Items()?;
    let folder = items.GetAt(change.at as u32)?.cast::<MUXC::ListBoxItem>()?;
    folder.SetContent(&row_content(&rows[change.at])?)?;
    for _ in 0..change.removed {
        items.RemoveAt(change.at as u32 + 1)?;
    }
    let inserted = rows.iter().enumerate().skip(change.at + 1);
    for (i, row) in inserted.take(change.inserted) {
        items.InsertAt(i as u32, &row_item(row)?)?;
    }
    Ok(())
}

pub fn tree_selected(list: &ListBox) -> Result<Option<usize>> {
    Ok(usize::try_from(list_box(list)?.SelectedIndex()?).ok())
}

pub fn tree_select(list: &mut ListBox, index: usize) -> Result<()> {
    let list = list_box(list)?;
    if list.SelectedIndex()? != index as i32 {
        list.SetSelectedIndex(index as i32)?;
    }
    list.ScrollIntoView(&list.Items()?.GetAt(index as u32)?)
}

fn row_item(row: &Row) -> Result<IInspectable> {
    let item = MUXC::ListBoxItem::new()?;
    item.SetPadding(MUX::Thickness {
        Left: 4.0,
        Top: 3.0,
        Right: 8.0,
        Bottom: 3.0,
    })?;
    item.SetContent(&row_content(row)?)?;
    item.cast()
}

fn row_content(row: &Row) -> Result<IInspectable> {
    let panel = MUXC::StackPanel::new()?;
    panel.SetOrientation(MUXC::Orientation::Horizontal)?;
    panel.SetSpacing(6.0)?;
    panel.SetMargin(MUX::Thickness {
        Left: row.depth as f64 * INDENT,
        Top: 0.0,
        Right: 0.0,
        Bottom: 0.0,
    })?;
    let (chevron, icon) = match row.kind {
        RowKind::Folder { expanded: true } => ("\u{E70D}", "\u{E838}"),
        RowKind::Folder { expanded: false } => ("\u{E76C}", "\u{E8B7}"),
        RowKind::Image => ("", "\u{E8B9}"),
    };
    let children = panel.Children()?;
    children.Append(&glyph(chevron, 9.0, 12.0)?)?;
    children.Append(&glyph(icon, 14.0, 16.0)?)?;
    let name = MUXC::TextBlock::new()?;
    name.SetText(&HSTRING::from(row.name.as_str()))?;
    name.SetVerticalAlignment(MUX::VerticalAlignment::Center)?;
    children.Append(&name)?;
    panel.cast()
}

fn glyph(text: &str, size: f64, width: f64) -> Result<MUXC::TextBlock> {
    let block = MUXC::TextBlock::new()?;
    block.SetFontFamily(&FontFamily::CreateInstanceWithName(&HSTRING::from(
        ICON_FONT,
    ))?)?;
    block.SetFontSize(size)?;
    block.SetWidth(width)?;
    block.SetVerticalAlignment(MUX::VerticalAlignment::Center)?;
    block.SetText(&HSTRING::from(text))?;
    Ok(block)
}
