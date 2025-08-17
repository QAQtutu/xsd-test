use std::io::{BufReader, Read, Write};
use std::path::Path;
use xsd_parser::quick_xml::{DeserializeSync, IoReader, WithSerializer, XmlReader};
use xsd_parser::Error;
mod xml;

fn main() -> Result<(), Error> {
    let file = std::fs::File::open(Path::new("xml/OFD.xml"))?;
    let reader = BufReader::new(file);
    let mut reader = IoReader::new(reader).with_error_info();
    let ofd = xml::Ofd::deserialize(&mut reader).unwrap();
    println!("{:?}", ofd);
    Ok(())
}
