use std::collections::HashMap;

use proc_macro2::Ident;
use rust_decimal::Decimal;
use serde::Deserialize;

use proc_macro2::TokenStream;

use quote::{format_ident, quote};

use serde_enum_str::{Deserialize_enum_str, Serialize_enum_str};

#[derive(Deserialize_enum_str, Serialize_enum_str, Debug, Clone)]
enum BoolPropType {
    #[serde(rename = "boolean")]
    Boolean,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct BoolFieldValue {
    #[serde(rename = "type")]
    _prop_type: BoolPropType,
}
impl BoolFieldValue {
    fn structitize() -> (TokenStream, TokenStream) {
        (quote! {bool}, quote! {})
    }
}

#[derive(Deserialize_enum_str, Serialize_enum_str, Debug, Clone)]
enum ArrayPropType {
    #[serde(rename = "array")]
    Array,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ArrayFieldValue {
    #[serde(rename = "type")]
    _prop_type: ArrayPropType,
    #[serde(rename = "minItems")]
    min_len: u64,
    #[serde(rename = "maxItems")]
    max_len: u64,
    items: Box<FieldValue>,
}
impl ArrayFieldValue {
    fn extra_validation(&self, struct_items: &Vec<&str>) -> Result<(), String> {
        match &*self.items {
            FieldValue::Array(_) => {
                Err("Nested arrays are not best practice so we are not allowing it".to_string())
            }
            _ => self.items.extra_validation(struct_items),
        }
    }
    fn structitize(
        &self,
        custom_validators: &mut HashMap<String, TokenStream>,
    ) -> (TokenStream, TokenStream) {
        let (subtype_validation, array_items_type) = match &*self.items {
            FieldValue::Array(_) => {
                panic!("Nested arrays are not best practice so we are not allowing it")
            }
            FieldValue::Int(int_field_value) => {
                let (func, func_name) = ArrayFieldValue::custom_int_vec_validator(
                    int_field_value.minimum,
                    int_field_value.maximum,
                );
                let func_name_cloned = func_name.clone();

                custom_validators.entry(func_name).or_insert(func);

                (
                    quote! {
                        #[validate(custom(function = #func_name_cloned))]
                    },
                    "i32",
                )
            },
            FieldValue::String(string_field_value) => {
                let (func, func_name) = ArrayFieldValue::custom_string_vec_validator(
                    string_field_value.min_length,
                    string_field_value.max_length,
                );
                let func_name_cloned = func_name.clone();

                custom_validators.entry(func_name).or_insert(func);

                (
                    quote! {
                        #[validate(custom(function = #func_name_cloned))]
                    },
                    "String",
                )
            }
            FieldValue::Number(_) => panic!("unimplemented creating vecs of numbers"),
            FieldValue::Ref(ref_field_val) => {
                (quote! {}, ref_field_val.get_object_name())
            }
            FieldValue::Bool(_) => panic!("unimplemented creating vec of bools"),
        };
        let array_items_type_ident = format_ident!("{array_items_type}");
        let typ = quote! {
            Vec<#array_items_type_ident>
        };

        let min = self.min_len;
        let max = self.max_len;
        let extra_validation = quote! {
            #[validate(length(min = #min, max = #max))]
            #subtype_validation
        };
        (typ, extra_validation)
    }
    fn custom_string_vec_validator(min: u64, max: u64) -> (TokenStream, String) {
        let name = format!("validate_string_vec_len_from_{min}_to_{max}");
        let name_ident = format_ident!("{name}");
        let function = quote! {
            fn #name_ident(vec: &Vec<String>) -> Result<(), ValidationError> {
                for s in vec {
                    if s.len() < #min as usize {
                        let mut err = ValidationError::new("string length constraint");
                        err.message = Some(std::borrow::Cow::from(format!("string: `{s}` length is less than min {}", #min)));
                        return Err(err);
                    }
                    if s.len() > #max as usize {
                        let mut err = ValidationError::new("string length constraint");
                        err.message = Some(std::borrow::Cow::from(format!("string: `{s}` length is greater than than max {}", #max)));
                        return Err(err);
                    }
                }
                Ok(())
            }
        };
        (function, name)
    }
    fn custom_int_vec_validator(min: i32, max: i32) -> (TokenStream, String) {
        let name = format!("validate_int_vec_len_from_{min}_to_{max}");
        let name_ident = format_ident!("{name}");
        let function = quote! {
            fn #name_ident(vec: &Vec<i32>) -> Result<(), ValidationError> {
                for int in vec {
                    if *int < #min {
                        let mut err = ValidationError::new("int size constraint");
                        err.message = Some(std::borrow::Cow::from(format!("value `{int}` is less than min {}", #min)));
                        return Err(err);
                    }
                    if *int > #max {
                        let mut err = ValidationError::new("int size constraint");
                        err.message = Some(std::borrow::Cow::from(format!("value `{int}` is greater than max {}", #max)));
                        return Err(err);
                    }
                }
                Ok(())
            }
        };
        (function, name)
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RefFieldValue {
    #[serde(rename = "$ref")]
    item_reference: String
}
impl RefFieldValue {
    fn extra_validation(&self, supporting_types: &Vec<&str>) -> Result<(), String> {
        let expected_start = "#/definitions/";
        if !self.item_reference.starts_with(expected_start) {
            return Err(format!("Only reference values that srart with `{expected_start}` is supported"));
        }

        let type_name: String = self.item_reference.chars().skip(14).take(14).collect();
        if type_name.len() == 0 {
            return Err(format!("A reverence should have a value after {expected_start}"));
        }
        
        if type_name.contains("/") {
            return Err(format!("Type name {type_name} should not contain a forward slash"));
        }

        if !supporting_types.contains(&type_name.as_str()) {
            return Err(format!("type {type_name} not defined anywhere"))
        }

        Ok(())
    }

    fn get_object_name(&self) -> &str {
        self.item_reference.split("/").last().unwrap()
    }

    fn structitize(&self) -> (TokenStream, TokenStream) {
        let ident = format_ident!("{}", self.get_object_name());
        (quote! {#ident}, quote! {})
    }
}



#[derive(Deserialize_enum_str, Serialize_enum_str, Debug, Clone)]
enum IntPropType {
    #[serde(rename = "integer")]
    Int,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct IntFieldValue {
    #[serde(rename = "type")]
    _prop_type: IntPropType,
    minimum: i32,
    maximum: i32,
}
impl IntFieldValue {
    fn structitize(&self) -> (TokenStream, TokenStream) {
        let typ = quote! {i32};
        let min = self.minimum;
        let max = self.maximum;
        let extra_validation = quote! {
            #[validate(range(min = #min, max = #max))]
        };
        (typ, extra_validation)
    }
}

#[derive(Deserialize_enum_str, Serialize_enum_str, Debug, Clone)]
enum EmailFormat {
    #[serde(rename = "email")]
    Email
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum StringFormatValue {
    Email(EmailFormat)
}

// TODO make pattern mandatory
#[derive(Deserialize_enum_str, Serialize_enum_str, Debug, Clone)]
enum StringPropType {
    #[serde(rename = "string")]
    String,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct StringFieldValue {
    #[serde(rename = "type")]
    _prop_type: StringPropType,
    #[serde(rename = "minLength")]
    min_length: u64,
    #[serde(rename = "maxLength")]
    max_length: u64,
    format: Option<StringFormatValue>,
}
impl StringFieldValue {
    fn structitize(&self) -> (TokenStream, TokenStream) {
        let typ = quote! {String};

        let min = self.min_length;
        let max = self.max_length;
        let mut extra_validation = quote! {
            #[validate(length(min = #min, max = #max))]
        };

        match &self.format {
            Some(format_value) => {
                match format_value {
                    StringFormatValue::Email(_) => {
                        let func_name = "validate_email";
                        extra_validation = quote! {
                            #extra_validation
                            #[validate(custom(function = #func_name))]
                        }
                    },
                    _ => todo!()
                }
            },
            None => {}
        }
        (typ, extra_validation)
    }
}

#[derive(Deserialize_enum_str, Serialize_enum_str, Debug, Clone)]
enum NumberPropType {
    #[serde(rename = "number")]
    Number,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct NumberFieldValue {
    #[serde(rename = "type")]
    _prop_type: NumberPropType,
    #[serde(deserialize_with = "rust_decimal::serde::arbitrary_precision::deserialize")]
    minimum: Decimal,
    #[serde(deserialize_with = "rust_decimal::serde::arbitrary_precision::deserialize")]
    maximum: Decimal,
}
impl NumberFieldValue {
    fn custom_decimal_validator(&self) -> (TokenStream, String) {
        let min_string_for_function_name = &self
            .minimum
            .to_string()
            .replace('.', "_point_")
            .replace('-', "negative");
        let max_string_for_function_name = &self
            .maximum
            .to_string()
            .replace('.', "_point_")
            .replace('-', "negative");
        let func_name = format!(
            "validate_decimal_from_{min_string_for_function_name}_to_{max_string_for_function_name}"
        );

        let min_str = &self.minimum.to_string();
        let max_str = &self.maximum.to_string();

        let name_ident = format_ident!("{func_name}");
        let function = quote! {
            fn #name_ident(dec: &Decimal) -> Result<(), ValidationError> {
                let min = Decimal::from_str_exact(#min_str).unwrap();
                if dec < &min {
                    return Err(ValidationError::new("decimal size is less than min"));
                }
                let max = Decimal::from_str_exact(#max_str).unwrap();
                if dec > &max {
                    return Err(ValidationError::new("decimal size is greater than max"));
                }
                Ok(())
            }
        };
        (function, func_name)
    }

    fn structitize(
        &self,
        custom_validators: &mut HashMap<String, TokenStream>,
    ) -> (TokenStream, TokenStream) {
        let typ = quote! {Decimal};

        let (function, func_name) = self.custom_decimal_validator();

        let extra_validation = quote! {
            #[serde(deserialize_with = "rust_decimal::serde::arbitrary_precision::deserialize")]
            #[validate(custom(function = #func_name))]
        };

        custom_validators.insert(func_name, function);

        (typ, extra_validation)
    }
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum FieldValue {
    Array(ArrayFieldValue),
    Int(IntFieldValue),
    String(StringFieldValue),
    Number(NumberFieldValue),
    Bool(BoolFieldValue),
    Ref(RefFieldValue),
}
impl FieldValue {
    fn extra_validation(&self, supporting_types: &Vec<&str>) -> Result<(), String> {
        match &self {
            FieldValue::Array(x) => x.extra_validation(supporting_types),
            FieldValue::Ref(x) => x.extra_validation(supporting_types),
            FieldValue::Int(_) | FieldValue::String(_) | FieldValue::Number(_) | FieldValue::Bool(_) => Ok(()),
        }
    }

    fn structitize(
        &self,
        name: &str,
        required: bool,
        custom_validators: &mut HashMap<String, TokenStream>,
    ) -> (TokenStream, (Ident, TokenStream)) {
        let (typ_without_req_check, extra_annotations) = match &self {
            FieldValue::Array(x) => x.structitize(custom_validators),
            FieldValue::Int(x) => x.structitize(),
            FieldValue::String(x) => x.structitize(),
            FieldValue::Number(x) => x.structitize(custom_validators),
            FieldValue::Bool(_) => BoolFieldValue::structitize(),
            FieldValue::Ref(x) => x.structitize()
        };
        let typ = if required {
            typ_without_req_check
        } else {
            quote! {
                Option<#typ_without_req_check>
            }
        };

        let name_ident = format_ident!("{name}");
        (extra_annotations, (name_ident, typ))
    }
}


#[derive(Deserialize_enum_str, Serialize_enum_str, Debug, Clone)]
enum ObjectPropType {
    #[serde(rename = "object")]
    Object,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ObjectFieldValue {
    #[serde(rename = "type")]
    _prop_type: ObjectPropType,

    required: Option<Vec<String>>,
    
    #[serde(with = "::serde_with::rust::maps_duplicate_key_is_error")]
    properties: HashMap<String, FieldValue>,
}
impl ObjectFieldValue {
    fn extra_validation(&self, supporting_types: &Vec<&str>) -> Result<(), String> {
        if let Some(required_field) = &self.required {
            for item in required_field {
                if !self.properties.contains_key(item) {
                    return Err(format!("Required value {item} not present in properties"));
                }
            }
        }
        for (name, prop) in &self.properties {
            prop.extra_validation(supporting_types)
                .map_err(|e| format!("When deserializing {name}: {e}"))?;
        }
        Ok(())
    }

    fn structitize(
        &self,
        title: &str,
        custom_validators: &mut HashMap<String, TokenStream>,
    ) -> TokenStream {
        let struct_name = format_ident!("{}", title);
        let mut struct_fields_parts: Vec<_> = self
            .properties
            .iter()
            .map(|(field_name, prop)| {
                let required = match &self.required {
                    None => false,
                    Some(req_list) => req_list.contains(field_name),
                };
                let s = prop.structitize(field_name, required, custom_validators);
                (field_name.clone(), s)
            })
            .collect();
        struct_fields_parts.sort_by(|a, b| a.0.cmp(&b.0));
        let struct_fields_parts: Vec<_> = struct_fields_parts
            .into_iter()
            .map(|(_field_name, s)| s)
            .collect();

        let struct_fields = &struct_fields_parts
            .iter()
            .map(|(extra_fields, (name, typ))| {
                quote! {
                    #extra_fields
                    #name: #typ,
                }
            })
            .collect::<Vec<TokenStream>>();

        let new_function_parameters = &struct_fields_parts
            .iter()
            .map(|(_, (name, typ))| {
                quote! {#name: #typ,}
            })
            .collect::<Vec<TokenStream>>();

        let name_list = &struct_fields_parts
            .iter()
            .map(|(_, (name, _))| name)
            .collect::<Vec<&Ident>>();

        quote! {
            #[derive(Debug, Deserialize, Serialize, Validate, Getter)]
            #[serde(deny_unknown_fields)]
            pub struct #struct_name {
                #(#struct_fields)*
            }
            impl #struct_name {
                pub fn new(#(#new_function_parameters)*) -> Result<#struct_name, String> {
                    let item = #struct_name {
                        #(#name_list),*
                    };

                    if let Err(errors) = item.validate() {
                        return Err(errors.to_string());
                    };
                    Ok(item)
                }
            }
        }
    }
}

fn create_email_validator() -> TokenStream {
    quote! {
        fn validate_email(email: &str) -> Result<(), ValidationError> {
            let _email = EmailAddress::from_str(email).map_err(|e| {
                let mut err = ValidationError::new("email validation");
                err.message = Some(std::borrow::Cow::from(format!("email: `{email}` is not valid: {e}")));
                err
            });
            
            Ok(())
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SchemaFile {
    #[serde(rename = "$schema")]
    _json_schema_version: Option<String>,
    #[serde(with = "::serde_with::rust::maps_duplicate_key_is_error")]
    definitions: HashMap<String, ObjectFieldValue>,
}

pub fn schema_to_struct(json_schema: &str) -> Result<TokenStream, String> {
    let schema: SchemaFile = serde_json::from_str(json_schema).map_err(|e| {
        format!(
            "Invalid JSON schema, it should be a list of json objects: {e}"
        )
    })?;

    let supporting_types_names = schema
        .definitions
        .iter()
        .filter(|(title, _)| !title.ends_with("Request") && !title.ends_with("Response"))
        .map(|(title, _)| title.as_ref())
        .collect::<Vec<&str>>();

    for (title, definition) in &schema.definitions {
        definition
            .extra_validation(&supporting_types_names)
            .map_err(|e| format!("for object {title}: {e}"))?;
    }

    let mut custom_validators: HashMap<String, TokenStream> = HashMap::new();
    custom_validators.insert("validate_email".to_string(), create_email_validator());

    let structs = &schema
        .definitions
        .iter()
        .map(|(title, definition)| definition.structitize(title, &mut custom_validators))
        .collect::<Vec<TokenStream>>();

    let custom_validator_functions = custom_validators.values().cloned()
        .collect::<Vec<TokenStream>>();

    let generated_file = quote! {
        use serde::{Deserialize, Serialize};
        use validator::{Validate, ValidationError};
        use rust_decimal::Decimal;
        use r_lombok_macros::Getter;
        use email_address::EmailAddress;
        use std::str::FromStr;

        #(#custom_validator_functions)*

        #(#structs)*
    };

    Ok(generated_file)
}
