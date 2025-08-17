use anyhow::{Error, anyhow};
use quote::ToTokens;
use std::fs::File;
use std::io::Write;
use std::process::{Command, Output, Stdio};
use xsd_parser::config::{IdentTriple, ParserFlags, RenderStep, Resolver, TypePostfix};
use xsd_parser::{
    Config, IdentType, MetaTypes, Schemas,
    config::{GeneratorFlags, InterpreterFlags, OptimizerFlags, Schema},
    exec_generator, exec_interpreter, exec_optimizer, exec_parser, exec_render,
};

fn main() -> Result<(), Error> {
    // Create the configuration that is used by the generation process. For more
    // details about the different values refer to the `simple` example or directly
    // to the documentation of the values.
    let schemas = vec!["xsd/Definition.xsd", "xsd/OFD.xsd", "xsd/Page.xsd"];
    // let schemas = all_xsd()?;
    let schemas = schemas.iter().map(|xsd| Schema::File(xsd.into())).collect();

    let mut config = Config::default();
    config.parser.resolver = vec![Resolver::File];
    config.parser.flags = ParserFlags::all();
    config.parser.schemas = schemas;
    config.interpreter.flags = InterpreterFlags::all();
    config.optimizer.flags = OptimizerFlags::all() - OptimizerFlags::REMOVE_DUPLICATES;
    config.generator.flags = GeneratorFlags::all();

    let mut postfix = TypePostfix::default();
    postfix.type_ = "".to_string();
    postfix.element = "".to_string();
    postfix.type_ = "".to_string();
    config.generator.type_postfix = postfix;

    let config = config.with_render_steps([
        RenderStep::Types,
        RenderStep::Defaults,
        RenderStep::NamespaceConstants,
        RenderStep::QuickXmlDeserialize {
            boxed_deserializer: false,
        },
        RenderStep::QuickXmlSerialize,
    ]);

    // Execute the different steps of the code generation process. The `define_custom_names`
    // function defines a custom step inside the process to set custom names for specified types.
    let schemas = exec_parser(config.parser)?;
    let meta_types = exec_interpreter(config.interpreter, &schemas)?;
    let meta_types = define_custom_names(&schemas, meta_types)?;
    let meta_types = exec_optimizer(config.optimizer, meta_types)?;
    let data_types = exec_generator(config.generator, &schemas, &meta_types)?;
    let module = exec_render(config.renderer, &data_types)?;
    let code = module.to_token_stream().to_string();

    // Print the generated code to stdout.
    println!("{code}");

    let code = rust_fmt_pretty_print(code)?;

    // let code = code.replace("pub type String = String;", "");

    let mut file = File::create("src/xml.rs")?;
    file.write_all(code.to_string().as_bytes())?;
    Ok(())
}

/// Define custom names for specific types.
fn define_custom_names(schemas: &Schemas, mut types: MetaTypes) -> Result<MetaTypes, Error> {
    let ident = IdentTriple {
        ns: None,
        name: "String".into(),
        type_: IdentType::BuildIn,
    }
    .resolve(schemas)?;

    let ty = types
        .items
        .get_mut(&ident)
        .ok_or_else(|| anyhow!("Unable to find `String` element in the types map!"))?;
    ty.display_name = Some("StringType".into());

    Ok(types)
}

fn all_xsd() -> Result<Vec<String>, Error> {
    let mut vec = Vec::new();
    for xml in std::fs::read_dir("xsd/")? {
        let xml = xml?;
        let name = xml.file_name().to_string_lossy().to_string();
        vec.push("xsd/".to_string() + name.as_str());
    }
    Ok(vec)
}

// A small helper to call `runtime` when generating file(s).
// This may be useful to compare different versions of generated files.
pub fn rust_fmt_pretty_print(code: String) -> Result<String, Error> {
    let mut child = Command::new("rustfmt")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;

    let mut stdin = child.stdin.take().unwrap();

    write!(stdin, "{code}")?;
    stdin.flush()?;
    drop(stdin);

    let Output {
        status,
        stdout,
        stderr,
    } = child.wait_with_output()?;

    let stdout = String::from_utf8_lossy(&stdout);
    let stderr = String::from_utf8_lossy(&stderr);

    if !status.success() {
        let code = status.code();
        match code {
            Some(code) => {
                if code != 0 {
                    panic!("The `rustfmt` command failed with return code {code}!\n{stderr}");
                }
            }
            None => {
                panic!("The `rustfmt` command failed!\n{stderr}")
            }
        }
    }

    Ok(stdout.into())
}
