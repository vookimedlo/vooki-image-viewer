//! Údaje z EXIFu pro panel s informacemi.

use exif::{Exif, Field, In, Rational, Tag, Value as Raw};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    Text(String),
    /// Id textu, který přeloží UI.
    Message(&'static str),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Property {
    /// Id popisku.
    pub id: &'static str,
    pub value: Value,
}

/// Přečte blok EXIF ve tvaru TIFF, tak jak ho vracejí dekodéry.
pub fn parse(raw: Vec<u8>) -> Vec<Property> {
    // Neúplná data dají aspoň to, co se přečíst povedlo.
    let mut reader = exif::Reader::new();
    let exif = reader
        .continue_on_error(true)
        .read_raw(raw)
        .or_else(|e| e.distill_partial_result(|_| ()));
    exif.map(|exif| properties(&exif)).unwrap_or_default()
}

fn properties(exif: &Exif) -> Vec<Property> {
    let field = |tag| exif.get_field(tag, In::PRIMARY);
    let with_unit = |tag| field(tag).map(|f| f.display_value().with_unit(exif).to_string());
    let plain = |tag| field(tag).map(|f| f.display_value().to_string());
    let list = [
        ("orientation", field(Tag::Orientation).and_then(orientation)),
        ("date", plain(Tag::DateTimeOriginal).map(Value::Text)),
        ("flash", field(Tag::Flash).and_then(flash)),
        ("iso", plain(Tag::PhotographicSensitivity).map(Value::Text)),
        ("aperture", with_unit(Tag::FNumber).map(Value::Text)),
        ("exposure", with_unit(Tag::ExposureTime).map(Value::Text)),
        ("focal_length", with_unit(Tag::FocalLength).map(Value::Text)),
        ("camera_maker", field(Tag::Make).and_then(text)),
        ("camera_model", field(Tag::Model).and_then(text)),
        ("lens_maker", field(Tag::LensMake).and_then(text)),
        ("lens_model", field(Tag::LensModel).and_then(text)),
        (
            "lens_focal_length",
            plain(Tag::LensSpecification).map(Value::Text),
        ),
        (
            "latitude",
            coordinate(exif, Tag::GPSLatitude, Tag::GPSLatitudeRef),
        ),
        (
            "longitude",
            coordinate(exif, Tag::GPSLongitude, Tag::GPSLongitudeRef),
        ),
        ("altitude", altitude(exif)),
    ];
    list.into_iter()
        .filter_map(|(id, value)| Some(Property { id, value: value? }))
        .collect()
}

/// Text bez uvozovek a výplně, prázdný se vynechá.
fn text(field: &Field) -> Option<Value> {
    let Raw::Ascii(parts) = &field.value else {
        return None;
    };
    let text = String::from_utf8_lossy(parts.first()?);
    let text = text.trim_matches(|c: char| c.is_whitespace() || c == '\0');
    (!text.is_empty()).then(|| Value::Text(text.to_owned()))
}

fn orientation(field: &Field) -> Option<Value> {
    const IDS: [&str; 8] = [
        "orientation.1",
        "orientation.2",
        "orientation.3",
        "orientation.4",
        "orientation.5",
        "orientation.6",
        "orientation.7",
        "orientation.8",
    ];
    let index = field.value.get_uint(0)?.checked_sub(1)?;
    IDS.get(index as usize).copied().map(Value::Message)
}

fn flash(field: &Field) -> Option<Value> {
    let fired = field.value.get_uint(0)? & 1 == 1;
    Some(Value::Message(if fired {
        "flash.fired"
    } else {
        "flash.off"
    }))
}

fn rationals(exif: &Exif, tag: Tag) -> Option<&[Rational]> {
    match &exif.get_field(tag, In::PRIMARY)?.value {
        Raw::Rational(values) if values.iter().all(|v| v.denom != 0) => Some(values),
        _ => None,
    }
}

/// Stupně, minuty a vteřiny se světovou stranou, např. `50° 5′ 12.3″ N`.
fn coordinate(exif: &Exif, tag: Tag, side: Tag) -> Option<Value> {
    let parts = rationals(exif, tag)?;
    let part = |i: usize| parts.get(i).map_or(0.0, Rational::to_f64);
    // Některé přístroje píšou desetinné minuty a vteřiny vynechají.
    let tenths = ((part(0) * 3600.0 + part(1) * 60.0 + part(2)) * 10.0).round() as u64;
    let side = match exif.get_field(side, In::PRIMARY).and_then(text) {
        Some(Value::Text(side)) => format!(" {side}"),
        _ => String::new(),
    };
    let (degrees, minutes) = (tenths / 36_000, tenths / 600 % 60);
    let seconds = (tenths % 600) as f64 / 10.0;
    Some(Value::Text(format!(
        "{degrees}° {minutes}′ {seconds}″{side}"
    )))
}

fn altitude(exif: &Exif) -> Option<Value> {
    let metres = rationals(exif, Tag::GPSAltitude)?.first()?.to_f64();
    let below = exif
        .get_field(Tag::GPSAltitudeRef, In::PRIMARY)
        .and_then(|f| f.value.get_uint(0).or_else(|| bytes(f)))
        == Some(1);
    let metres = (if below { -metres } else { metres } * 10.0).round() / 10.0;
    Some(Value::Text(format!("{metres} m")))
}

fn bytes(field: &Field) -> Option<u32> {
    match &field.value {
        Raw::Byte(values) => values.first().map(|v| u32::from(*v)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use exif::experimental::Writer;

    use super::*;

    fn raw(fields: &[(Tag, Raw)]) -> Vec<u8> {
        let fields: Vec<Field> = fields
            .iter()
            .map(|(tag, value)| Field {
                tag: *tag,
                ifd_num: In::PRIMARY,
                value: value.clone(),
            })
            .collect();
        let mut writer = Writer::new();
        fields.iter().for_each(|f| writer.push_field(f));
        let mut out = Cursor::new(Vec::new());
        writer.write(&mut out, false).unwrap();
        out.into_inner()
    }

    fn ascii(text: &str) -> Raw {
        Raw::Ascii(vec![text.as_bytes().to_vec()])
    }

    fn ratio(pairs: &[(u32, u32)]) -> Raw {
        Raw::Rational(
            pairs
                .iter()
                .map(|(n, d)| Rational::from((*n, *d)))
                .collect(),
        )
    }

    #[test]
    fn camera_and_position_are_readable() {
        let list = parse(raw(&[
            (Tag::Orientation, Raw::Short(vec![6])),
            (Tag::Make, ascii("Canon  ")),
            (Tag::Model, ascii("   ")),
            (Tag::FNumber, ratio(&[(28, 10)])),
            (Tag::ExposureTime, ratio(&[(1, 250)])),
            (Tag::FocalLength, ratio(&[(50, 1)])),
            (Tag::Flash, Raw::Short(vec![0x19])),
            (Tag::PhotographicSensitivity, Raw::Short(vec![400])),
            (Tag::DateTimeOriginal, ascii("2023:05:01 12:30:00")),
            (Tag::GPSLatitude, ratio(&[(50, 1), (5, 1), (123, 10)])),
            (Tag::GPSLatitudeRef, ascii("N")),
            (Tag::GPSLongitude, ratio(&[(14, 1), (255, 10), (0, 1)])),
            (Tag::GPSLongitudeRef, ascii("E")),
            (Tag::GPSAltitude, ratio(&[(2354, 10)])),
            (Tag::GPSAltitudeRef, Raw::Byte(vec![1])),
        ]));
        let get = |id: &str| list.iter().find(|p| p.id == id).map(|p| p.value.clone());
        let text = |t: &str| Some(Value::Text(t.into()));
        assert_eq!(get("orientation"), Some(Value::Message("orientation.6")));
        assert_eq!(get("camera_maker"), text("Canon"));
        assert_eq!(get("camera_model"), None);
        assert_eq!(get("aperture"), text("f/2.8"));
        assert_eq!(get("exposure"), text("1/250 s"));
        assert_eq!(get("focal_length"), text("50 mm"));
        assert_eq!(get("flash"), Some(Value::Message("flash.fired")));
        assert_eq!(get("iso"), text("400"));
        assert_eq!(get("date"), text("2023-05-01 12:30:00"));
        assert_eq!(get("latitude"), text("50° 5′ 12.3″ N"));
        assert_eq!(get("longitude"), text("14° 25′ 30″ E"));
        assert_eq!(get("altitude"), text("-235.4 m"));
    }

    #[test]
    fn damaged_data_do_not_panic() {
        assert!(parse(Vec::new()).is_empty());
        assert!(parse(b"nesmysl".to_vec()).is_empty());
        let zero = raw(&[(Tag::GPSLatitude, ratio(&[(1, 0), (0, 0), (0, 0)]))]);
        assert!(parse(zero).is_empty());
    }
}
