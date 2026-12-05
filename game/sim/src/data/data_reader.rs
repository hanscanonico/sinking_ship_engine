//! One exported resource being read into its class (`Data/DataReader.cs`).
//!
//! A JSON object whose "class" is the class's name in the Godot game and whose other fields
//! are that class's, by their Godot names. A loader reads every field it has and then calls
//! `end()`: a field the object lacks, one of the wrong kind, and one the loader never read
//! are each a `DataError`, so a renamed field fails a test and not a match.
//!
//! A number is read as Godot holds it. A float of a script (`read_double`) is 64-bit there
//! and is the double nearest its text. A component of a vector or of a rectangle, and a
//! number of a packed array of 32-bit floats (`read_vec2`, `read_vec3`, `read_rect2`,
//! `read_vec2_array`, `read_vec3_array`, `read_float32_array`), is a 32-bit float there,
//! written as its shortest text: it is read as that float (`SimMath::round_to_single`), 0.1
//! as 0.100000001490116…, so the sim plays the numbers the Godot game plays.

use std::collections::HashSet;

use crate::data::data_exception::DataError;
use crate::data::json_value::{JsonKind, JsonValue};
use crate::rect2::Rect2;
use crate::sim_math::SimMath;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use crate::vec4::Vec4;

const CLASS_FIELD: &str = "class";

/// A reader of one object of a class (C# `DataReader`).
#[derive(Debug)]
pub struct DataReader<'a> {
    value: &'a JsonValue,
    where_: String,
    /// The fields read; only asked whether it holds one, never walked.
    read: HashSet<String>,
}

impl<'a> DataReader<'a> {
    /// A reader of an object of a class; `where_` says which, for a refusal's message.
    pub fn new(value: &'a JsonValue, class_name: &str, where_: &str) -> Result<Self, DataError> {
        if value.kind != JsonKind::Object {
            return Err(DataError::new(format!(
                "{where_}: a {class_name} should be here"
            )));
        }

        let named = value.field(CLASS_FIELD);
        let names_it =
            matches!(named, Some(n) if n.kind == JsonKind::String && n.text == class_name);
        if !names_it {
            let found = match named {
                Some(n) if n.kind == JsonKind::String => n.text.as_str(),
                _ => "none",
            };
            return Err(DataError::new(format!(
                "{where_}: a {class_name} should be here, not {found}"
            )));
        }

        let mut read = HashSet::new();
        read.insert(CLASS_FIELD.to_string());
        Ok(DataReader {
            value,
            where_: where_.to_string(),
            read,
        })
    }

    /// Which object this is: its file and its way in from the file's root (C#'s `Where`).
    pub fn where_(&self) -> &str {
        &self.where_
    }

    /// The class an object says it is, or empty where it says none.
    pub fn class_of(value: &JsonValue) -> &str {
        let named = if value.kind == JsonKind::Object {
            value.field(CLASS_FIELD)
        } else {
            None
        };
        match named {
            Some(n) if n.kind == JsonKind::String => &n.text,
            _ => "",
        }
    }

    /// A field as it was read, for a loader of a class this reader's does not know.
    pub fn raw(&mut self, name: &str) -> Result<&'a JsonValue, DataError> {
        let value: &'a JsonValue = self.value;
        match value.field(name) {
            None => Err(DataError::new(format!(
                "{}: the field {name} is missing",
                self.where_
            ))),
            Some(field) => {
                self.read.insert(name.to_string());
                Ok(field)
            }
        }
    }

    /// Leaves a field unread on purpose: one whose class a later loader reads.
    pub fn skip(&mut self, name: &str) -> Result<(), DataError> {
        self.raw(name).map(|_| ())
    }

    pub fn read_double(&mut self, name: &str) -> Result<f64, DataError> {
        let value = self.raw(name)?;
        self.as_double(value, name)
    }

    pub fn read_int(&mut self, name: &str) -> Result<i32, DataError> {
        let value = self.read_long(name)?;
        i32::try_from(value).map_err(|_| self.wrong(name, "a whole number that fits 32 bits"))
    }

    pub fn read_long(&mut self, name: &str) -> Result<i64, DataError> {
        let value = self.raw(name)?;
        if value.kind != JsonKind::Number {
            return Err(self.wrong(name, "a whole number"));
        }

        value
            .text
            .parse::<i64>()
            .map_err(|_| self.wrong(name, "a whole number"))
    }

    /// An enum's number, which must be one of its first count values.
    pub fn read_enum(&mut self, name: &str, count: i32) -> Result<i32, DataError> {
        let value = self.read_int(name)?;
        if value < 0 || value >= count {
            return Err(self.wrong(name, &format!("one of its enum's {count} values")));
        }

        Ok(value)
    }

    pub fn read_bool(&mut self, name: &str) -> Result<bool, DataError> {
        let value = self.raw(name)?;
        if value.kind != JsonKind::Bool {
            return Err(self.wrong(name, "true or false"));
        }

        Ok(value.flag)
    }

    pub fn read_string(&mut self, name: &str) -> Result<String, DataError> {
        let value = self.raw(name)?;
        if value.kind != JsonKind::String {
            return Err(self.wrong(name, "a string"));
        }

        Ok(value.text.clone())
    }

    pub fn read_vec2(&mut self, name: &str) -> Result<Vec2, DataError> {
        let value = self.raw(name)?;
        let parts = self.numbers(value, name, 2)?;
        Ok(Vec2::new(parts[0], parts[1]))
    }

    pub fn read_vec3(&mut self, name: &str) -> Result<Vec3, DataError> {
        let value = self.raw(name)?;
        let parts = self.numbers(value, name, 3)?;
        Ok(Vec3::new(parts[0], parts[1], parts[2]))
    }

    /// A rectangle: x, y, width, height.
    pub fn read_rect2(&mut self, name: &str) -> Result<Rect2, DataError> {
        let value = self.raw(name)?;
        let parts = self.numbers(value, name, 4)?;
        Ok(Rect2::from_xywh(parts[0], parts[1], parts[2], parts[3]))
    }

    /// A packed array of 32-bit floats, each as the float Godot holds.
    pub fn read_float32_array(&mut self, name: &str) -> Result<Vec<f64>, DataError> {
        let items = self.items(name)?;
        let mut read = Vec::with_capacity(items.len());
        for item in items {
            read.push(SimMath::round_to_single(self.as_double(item, name)?));
        }

        Ok(read)
    }

    /// A packed array of 64-bit floats, each as written.
    pub fn read_double_array(&mut self, name: &str) -> Result<Vec<f64>, DataError> {
        let items = self.items(name)?;
        let mut read = Vec::with_capacity(items.len());
        for item in items {
            read.push(self.as_double(item, name)?);
        }

        Ok(read)
    }

    /// A colour: red, green, blue and alpha, each the 32-bit float Godot's colours hold.
    pub fn read_color(&mut self, name: &str) -> Result<Vec4, DataError> {
        let value = self.raw(name)?;
        let parts = self.numbers(value, name, 4)?;
        Ok(Vec4::new(parts[0], parts[1], parts[2], parts[3]))
    }

    pub fn read_strings(&mut self, name: &str) -> Result<Vec<String>, DataError> {
        let items = self.items(name)?;
        let mut read = Vec::with_capacity(items.len());
        for item in items {
            if item.kind != JsonKind::String {
                return Err(self.wrong(name, "an array of strings"));
            }

            read.push(item.text.clone());
        }

        Ok(read)
    }

    pub fn read_vec2_array(&mut self, name: &str) -> Result<Vec<Vec2>, DataError> {
        let items = self.items(name)?;
        let mut read = Vec::with_capacity(items.len());
        for item in items {
            let parts = self.numbers(item, name, 2)?;
            read.push(Vec2::new(parts[0], parts[1]));
        }

        Ok(read)
    }

    pub fn read_vec3_array(&mut self, name: &str) -> Result<Vec<Vec3>, DataError> {
        let items = self.items(name)?;
        let mut read = Vec::with_capacity(items.len());
        for item in items {
            let parts = self.numbers(item, name, 3)?;
            read.push(Vec3::new(parts[0], parts[1], parts[2]));
        }

        Ok(read)
    }

    /// A field holding one resource, or `None` where it holds none.
    pub fn read_object(&mut self, name: &str) -> Result<Option<&'a JsonValue>, DataError> {
        let value = self.raw(name)?;
        if value.kind == JsonKind::Null {
            return Ok(None);
        }

        if value.kind != JsonKind::Object {
            return Err(self.wrong(name, "a resource or null"));
        }

        Ok(Some(value))
    }

    /// A field holding an array of resources, each read by its class's loader. A null
    /// among them stays a `None` in the list, for the class's problems to tell.
    pub fn read_objects<T>(
        &mut self,
        name: &str,
        mut read: impl FnMut(&'a JsonValue, &str) -> Result<T, DataError>,
    ) -> Result<Vec<Option<T>>, DataError> {
        let items = self.items(name)?;
        let mut found = Vec::with_capacity(items.len());
        for (index, item) in items.iter().enumerate() {
            if item.kind == JsonKind::Null {
                found.push(None);
            } else {
                found.push(Some(read(item, &self.at_index(name, index))?));
            }
        }

        Ok(found)
    }

    /// A field holding an array of resources, each read by its class's loader, none of them
    /// null: the sim's lists of parts hold no `None` (docs/sim-architecture.md, nullable),
    /// so a null is refused here, where C#'s `ReadObjects` keeps it for the class's
    /// `Problems()` to tell. No exported file holds one.
    pub fn read_list<T>(
        &mut self,
        name: &str,
        read: impl FnMut(&'a JsonValue, &str) -> Result<T, DataError>,
    ) -> Result<Vec<T>, DataError> {
        let read = self.read_objects(name, read)?;
        let mut whole = Vec::with_capacity(read.len());
        for (index, item) in read.into_iter().enumerate() {
            match item {
                Some(item) => whole.push(item),
                None => {
                    return Err(DataError::new(format!(
                        "{}: is null, and the sim's lists hold none",
                        self.at_index(name, index)
                    )))
                }
            }
        }

        Ok(whole)
    }

    /// A field holding an array, its items as they were read.
    pub fn items(&mut self, name: &str) -> Result<&'a Vec<JsonValue>, DataError> {
        let value = self.raw(name)?;
        if value.kind != JsonKind::Array {
            return Err(self.wrong(name, "an array"));
        }

        Ok(&value.items)
    }

    /// Where the item at an index of an array field is, for its own reader (C#'s `At(name, index)`).
    pub fn at_index(&self, name: &str, index: usize) -> String {
        format!("{}.{name}[{index}]", self.where_)
    }

    /// Where a field's resource is, for its own reader (C#'s `At(name)`).
    pub fn at(&self, name: &str) -> String {
        format!("{}.{name}", self.where_)
    }

    /// Refuses the object if it has a field no one read.
    pub fn end(&self) -> Result<(), DataError> {
        for name in self.value.names() {
            if !self.read.contains(name) {
                return Err(DataError::new(format!(
                    "{}: the field {name} is not known",
                    self.where_
                )));
            }
        }

        Ok(())
    }

    /// The components of a vector, each the 32-bit float Godot's vectors hold.
    fn numbers(&self, value: &JsonValue, name: &str, count: usize) -> Result<Vec<f64>, DataError> {
        if value.kind != JsonKind::Array || value.items.len() != count {
            return Err(self.wrong(name, &format!("{count} numbers")));
        }

        let mut parts = Vec::with_capacity(count);
        for item in &value.items {
            parts.push(SimMath::round_to_single(self.as_double(item, name)?));
        }

        Ok(parts)
    }

    /// A number, or one of the strings the export writes for a float that is none.
    fn as_double(&self, value: &JsonValue, name: &str) -> Result<f64, DataError> {
        if value.kind == JsonKind::Number {
            return Ok(value.number);
        }

        if value.kind == JsonKind::String {
            match value.text.as_str() {
                "inf" => return Ok(f64::INFINITY),
                "-inf" => return Ok(f64::NEG_INFINITY),
                "nan" => return Ok(f64::NAN),
                _ => {}
            }
        }

        Err(self.wrong(name, "a number"))
    }

    fn wrong(&self, name: &str, wanted: &str) -> DataError {
        DataError::new(format!(
            "{}: the field {name} should be {wanted}",
            self.where_
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::DataReader;
    use crate::data::json::Json;

    const SPOT: &str =
        "{\"class\": \"WeakSpot\", \"name\": \"joint\", \"x\": 1.5, \"share\": 0.5, \"wrecks\": [\"a\", \"b\"]}";

    /// A loader as the sinking's are written, for the refusals (C# `SinkingLoaders.ReadWeakSpot`).
    fn read_weak_spot(text: &str) -> Result<(String, f64, f64, Vec<String>), String> {
        let value = Json::parse(text).map_err(|e| e.message)?;
        let mut reader = DataReader::new(&value, "WeakSpot", "test").map_err(|e| e.message)?;
        let name = reader.read_string("name").map_err(|e| e.message)?;
        let x = reader.read_double("x").map_err(|e| e.message)?;
        let share = reader.read_double("share").map_err(|e| e.message)?;
        let wrecks = reader.read_strings("wrecks").map_err(|e| e.message)?;
        reader.end().map_err(|e| e.message)?;
        Ok((name, x, share, wrecks))
    }

    #[test]
    fn a_loader_reads_its_class() {
        let (name, x, share, wrecks) = read_weak_spot(SPOT).unwrap();
        assert_eq!(name, "joint");
        assert_eq!(x, 1.5);
        assert_eq!(share, 0.5);
        assert_eq!(wrecks, vec!["a", "b"]);
    }

    #[test]
    fn a_loader_refuses_a_missing_field() {
        let text = SPOT.replace(", \"share\": 0.5", "");
        assert_eq!(
            read_weak_spot(&text).unwrap_err(),
            "test: the field share is missing"
        );
    }

    #[test]
    fn a_loader_refuses_an_unknown_field() {
        let text = SPOT.replace("\"x\": 1.5", "\"x\": 1.5, \"y\": 2.0");
        assert_eq!(
            read_weak_spot(&text).unwrap_err(),
            "test: the field y is not known"
        );
    }

    #[test]
    fn a_loader_refuses_another_class_and_another_kind() {
        assert_eq!(
            read_weak_spot(&SPOT.replace("WeakSpot", "MassItem")).unwrap_err(),
            "test: a WeakSpot should be here, not MassItem"
        );
        assert_eq!(
            read_weak_spot(&SPOT.replace("1.5", "\"1.5\"")).unwrap_err(),
            "test: the field x should be a number"
        );
        assert_eq!(
            read_weak_spot("[]").unwrap_err(),
            "test: a WeakSpot should be here"
        );
        assert_eq!(
            read_weak_spot("{\"name\": 1}").unwrap_err(),
            "test: a WeakSpot should be here, not none"
        );
    }

    #[test]
    fn a_float_that_is_no_number_is_read_from_its_name() {
        let value = Json::parse(
            "{\"class\": \"X\", \"a\": \"inf\", \"b\": \"-inf\", \"c\": \"nan\", \"d\": 3, \"e\": 2.5}",
        )
        .unwrap();
        let mut reader = DataReader::new(&value, "X", "test").unwrap();
        assert_eq!(reader.read_double("a").unwrap(), f64::INFINITY);
        assert_eq!(reader.read_double("b").unwrap(), f64::NEG_INFINITY);
        assert!(reader.read_double("c").unwrap().is_nan());
        assert_eq!(reader.read_int("d").unwrap(), 3);
        assert!(reader.read_int("e").is_err());
        assert!(reader.read_enum("d", 3).is_err());
        assert_eq!(reader.read_enum("d", 4).unwrap(), 3);
        reader.end().unwrap();
    }

    #[test]
    fn a_whole_number_must_fit() {
        let value = Json::parse(
            "{\"class\": \"X\", \"big\": 9223372036854775807, \"bigger\": 9223372036854775808, \"wide\": 2147483648}",
        )
        .unwrap();
        let mut reader = DataReader::new(&value, "X", "test").unwrap();
        assert_eq!(reader.read_long("big").unwrap(), i64::MAX);
        assert!(reader.read_long("bigger").is_err());
        assert_eq!(
            reader.read_int("wide").unwrap_err().message,
            "test: the field wide should be a whole number that fits 32 bits"
        );
    }

    #[test]
    fn a_vector_is_read_as_the_floats_godot_holds() {
        // A script's float is 64-bit in Godot and reads to the double nearest its text; a
        // vector's component, a rectangle's and a number of a packed array of 32-bit floats
        // are 32-bit there, and read to that float: 0.1 to 0.100000001490116…
        let value = Json::parse(
            "{\"class\": \"X\", \"scalar\": 0.1, \"two\": [0.1, -7.6], \"three\": [60.905, 0.5, \"inf\"], \"rect\": [0.1, 0.2, 0.3, 0.4], \"twos\": [[0.1, 0.2]], \"threes\": [[0.1, 0.2, 0.3]], \"floats\": [0.25, 0.1]}",
        )
        .unwrap();
        let mut reader = DataReader::new(&value, "X", "test").unwrap();
        assert_eq!(reader.read_double("scalar").unwrap(), 0.1);
        let two = reader.read_vec2("two").unwrap();
        assert_eq!(two.x, 0.1f32 as f64);
        assert_ne!(two.x, 0.1);
        assert_eq!(two.y, -7.6f32 as f64);
        let three = reader.read_vec3("three").unwrap();
        assert_eq!(three.x, 60.905f32 as f64);
        assert_eq!(three.y, 0.5);
        assert_eq!(three.z, f64::INFINITY);
        let rect = reader.read_rect2("rect").unwrap();
        assert_eq!(rect.position.x, 0.1f32 as f64);
        assert_eq!(rect.size.y, 0.4f32 as f64);
        assert_eq!(reader.read_vec2_array("twos").unwrap()[0].y, 0.2f32 as f64);
        assert_eq!(
            reader.read_vec3_array("threes").unwrap()[0].z,
            0.3f32 as f64
        );
        assert_eq!(
            reader.read_float32_array("floats").unwrap(),
            vec![0.25, 0.1f32 as f64]
        );
        reader.end().unwrap();
    }

    #[test]
    fn objects_are_read_by_their_loader_and_nulls_kept() {
        let value = Json::parse(
            "{\"class\": \"X\", \"one\": null, \"many\": [{\"class\": \"Y\", \"v\": 1}, null, {\"class\": \"Y\", \"v\": 2}]}",
        )
        .unwrap();
        let mut reader = DataReader::new(&value, "X", "file.json").unwrap();
        assert!(reader.read_object("one").unwrap().is_none());
        let read = reader
            .read_objects("many", |item, where_| {
                let mut inner = DataReader::new(item, "Y", where_)?;
                let v = inner.read_int("v")?;
                inner.end()?;
                Ok((v, where_.to_string()))
            })
            .unwrap();
        assert_eq!(
            read,
            vec![
                Some((1, "file.json.many[0]".to_string())),
                None,
                Some((2, "file.json.many[2]".to_string()))
            ]
        );
        assert_eq!(
            DataReader::class_of(&value.field("many").unwrap().items[0]),
            "Y"
        );
        assert_eq!(DataReader::class_of(&value), "X");
        assert_eq!(DataReader::class_of(value.field("one").unwrap()), "");
        reader.end().unwrap();
    }
}
