//! Náhradní implementace jen nad veřejným API winia.

use vooki_core::tree::{Row, Splice};
use winio::prelude::*;

use super::{HostEvent, TreeEvent};
use vooki_core::action::Action;

pub const HAS_FULLSCREEN: bool = false;
/// Události kolečka chodí z plátna winia, ne z [`attach`].
pub const NATIVE_INPUT: bool = false;

pub fn attach(
    _window: &Window,
    _canvas: &Canvas,
    _send: impl Fn(HostEvent) + Send + Clone + 'static,
) -> Result<()> {
    Ok(())
}

pub fn host_size(window: &Window) -> Result<Size> {
    window.client_size()
}

pub fn scale(_canvas: &Canvas) -> f64 {
    1.0
}

pub fn set_fullscreen(_window: &Window, _on: bool) -> Result<()> {
    Ok(())
}

pub fn focus(_canvas: &Canvas) -> Result<()> {
    Ok(())
}

pub fn decorate_menu_item<T>(_item: &T, _action: Action) -> Result<()> {
    Ok(())
}

pub fn decorate_tool_button(button: &mut ToolBarButton, action: Action) -> Result<()> {
    button.set_text(action.label())
}

pub fn decorate_tool_check(button: &mut ToolBarCheckBox, action: Action) -> Result<()> {
    button.set_text(action.label())
}

pub fn tree_attach(
    _list: &ListBox,
    _send: impl Fn(TreeEvent) + Send + Clone + 'static,
) -> Result<()> {
    Ok(())
}

pub fn tree_reset(list: &mut ListBox, rows: &[Row]) -> Result<()> {
    list.set_items(rows.iter().map(text))
}

pub fn tree_splice(list: &mut ListBox, rows: &[Row], change: Splice) -> Result<()> {
    list.set(change.at, text(&rows[change.at]))?;
    for _ in 0..change.removed {
        list.remove(change.at + 1)?;
    }
    for i in change.at + 1..=change.at + change.inserted {
        list.insert(i, text(&rows[i]))?;
    }
    Ok(())
}

pub fn tree_selected(list: &ListBox) -> Result<Option<usize>> {
    for i in 0..list.len()? {
        if list.is_selected(i)? {
            return Ok(Some(i));
        }
    }
    Ok(None)
}

pub fn tree_select(list: &mut ListBox, index: usize) -> Result<()> {
    list.set_selected(index, true)
}

fn text(row: &Row) -> String {
    let mark = match (row.is_folder(), row.is_expanded()) {
        (true, true) => "▾ ",
        (true, false) => "▸ ",
        _ => "   ",
    };
    format!("{}{mark}{}", "    ".repeat(row.depth), row.name)
}

pub fn name_button(button: &mut Button, text: &str) -> Result<()> {
    button.set_text(text)
}
