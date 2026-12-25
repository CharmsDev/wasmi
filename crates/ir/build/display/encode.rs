use crate::build::{
    display::{Indent, ident::DisplayIdent, utils::DisplaySequence},
    ident::SnakeCase,
    isa::Isa,
    op::{
        BinaryOp,
        BranchTableOp,
        CallIndirectOp,
        CmpBranchOp,
        Field,
        GenericOp,
        GlobalGetOp,
        GlobalSetOp,
        LoadOp,
        ReplaceLaneOp,
        SelectOp,
        StoreOp,
        TableGetOp,
        TableSetOp,
        TernaryOp,
        UnaryOp,
        V128ExtractLaneOp,
    },
};
use core::fmt::{self, Display};

pub struct DisplayEncode<T> {
    pub value: T,
    pub indent: Indent,
}

impl<T> DisplayEncode<T> {
    pub fn new(value: T, indent: Indent) -> Self {
        Self { value, indent }
    }

    pub fn map<V>(&self, value: V) -> DisplayEncode<V> {
        DisplayEncode {
            value,
            indent: self.indent,
        }
    }
}

impl<'a, T> DisplayEncode<&'a T> {
    fn display_encode(&self, f: &mut fmt::Formatter, fields: &[Option<Field>]) -> fmt::Result
    where
        DisplayIdent<&'a T>: Display,
    {
        let indent = self.indent;
        let camel_ident = DisplayIdent::camel(self.value);
        let match_params = DisplaySequence::new(
            ", ",
            fields
                .iter()
                .filter_map(Option::as_ref)
                .map(|field| field.ident)
                .map(SnakeCase),
        );
        write!(
            f,
            "\
            {indent}Self::{camel_ident} {{ {match_params} }} => {{\n\
            {indent}    (OpCode::{camel_ident}, {match_params}).encode(encoder)\n\
            {indent}}}\n\
            "
        )
    }
}

/// Number of `Op` variants handled by each outlined `encode_chunk_{i}` helper.
///
/// Splitting `Op::encode` keeps every generated function well below the
/// Internet Computer's per-function Wasm complexity limit of 1,000,000.
const ENCODE_CHUNK_SIZE: usize = 64;

impl Display for DisplayEncode<&'_ Isa> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // `chunked-encode` outlines `Op::encode` into per-chunk helpers.
        if cfg!(feature = "chunked-encode") {
            return self.fmt_chunked(f);
        }
        let indent = self.indent;
        let impls = DisplaySequence::new(
            "",
            self.value
                .ops
                .iter()
                .map(|op| DisplayEncode::new(op, indent.inc_by(3))),
        );
        write!(
            f,
            "\
            {indent}impl Encode for Op {{\n\
            {indent}    fn encode<E: Encoder>(&self, encoder: &mut E) -> Result<E::Pos, E::Error> {{\n\
            {indent}        match self {{\n\
                                {impls}\n\
            {indent}        }}\n\
            {indent}    }}\n\
            {indent}}}\n\
        "
        )
    }
}

impl DisplayEncode<&'_ Isa> {
    fn fmt_chunked(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let indent = self.indent;
        let chunks = self.value.ops.chunks(ENCODE_CHUNK_SIZE);
        writeln!(f, "{indent}impl Encode for Op {{")?;
        writeln!(
            f,
            "{indent}    fn encode<E: Encoder>(&self, encoder: &mut E) -> Result<E::Pos, E::Error> {{"
        )?;
        writeln!(f, "{indent}        match self {{")?;
        for (i, chunk) in chunks.clone().enumerate() {
            write!(f, "{indent}            ")?;
            for (j, op) in chunk.iter().enumerate() {
                if j > 0 {
                    write!(f, " | ")?;
                }
                write!(f, "Self::{} {{ .. }}", DisplayIdent::camel(op))?;
            }
            writeln!(f, " => self.encode_chunk_{i}(encoder),")?;
        }
        writeln!(f, "{indent}        }}")?;
        writeln!(f, "{indent}    }}")?;
        writeln!(f, "{indent}}}")?;
        writeln!(f)?;
        writeln!(f, "{indent}impl Op {{")?;
        for (i, chunk) in chunks.enumerate() {
            let arms = DisplaySequence::new(
                "",
                chunk
                    .iter()
                    .map(|op| DisplayEncode::new(op, indent.inc_by(3))),
            );
            write!(
                f,
                "\
            {indent}    #[inline(never)]\n\
            {indent}    fn encode_chunk_{i}<E: Encoder>(&self, encoder: &mut E) -> Result<E::Pos, E::Error> {{\n\
            {indent}        match self {{\n\
                                {arms}\n\
            {indent}            _ => unreachable!(),\n\
            {indent}        }}\n\
            {indent}    }}\n\
            "
            )?;
        }
        writeln!(f, "{indent}}}")
    }
}

macro_rules! impl_display_encode {
    ( $($ty:ty),* $(,)? ) => {
        $(
            impl Display for DisplayEncode<&'_ $ty> {
                fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                    let fields = self.value.fields().map(Option::from);
                    self.display_encode(f, &fields)
                }
            }
        )*
    };
}
impl_display_encode! {
    UnaryOp,
    BinaryOp,
    TernaryOp,
    CmpBranchOp,
    CallIndirectOp,
    BranchTableOp,
    SelectOp,
    LoadOp,
    GlobalGetOp,
    GlobalSetOp,
    StoreOp,
    TableGetOp,
    TableSetOp,
    ReplaceLaneOp,
    V128ExtractLaneOp,
}

impl<const N: usize> Display for DisplayEncode<&'_ GenericOp<N>> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let fields = self.value.fields.map(Option::from);
        self.display_encode(f, &fields)
    }
}
