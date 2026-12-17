//! Tokens: the input elements of ECMA-262 chapter 12 (12.1 InputElementDiv and its siblings).

use crate::error::Span;

/// What a token is. Keywords are `Ident` tokens: which names are reserved depends on the
/// context (strict mode, generator, async, module), so the parser decides (12.7.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum T {
    Eof,
    /// IdentifierName (12.7), keywords included.
    Ident,
    /// PrivateIdentifier :: `#` IdentifierName (12.7)
    PrivateName,
    /// NumericLiteral without the BigInt suffix (12.9.3).
    Num,
    /// NumericLiteral with BigIntLiteralSuffix `n` (12.9.3).
    BigInt,
    /// StringLiteral (12.9.4).
    Str,
    /// NoSubstitutionTemplate, TemplateHead, TemplateMiddle, TemplateTail (12.9.6): see
    /// `Token::template_head` / `template_tail`.
    Template,
    /// RegularExpressionLiteral (12.9.5).
    RegExp,

    // 12.8 Punctuators
    LBrace,
    RBrace,
    LParen,
    RParen,
    LBracket,
    RBracket,
    Dot,
    Ellipsis,
    Semi,
    Comma,
    Lt,
    Gt,
    LtEq,
    GtEq,
    EqEq,
    NotEq,
    EqEqEq,
    NotEqEq,
    Plus,
    Minus,
    Star,
    Percent,
    StarStar,
    PlusPlus,
    MinusMinus,
    Shl,
    Shr,
    UShr,
    Amp,
    Pipe,
    Caret,
    Bang,
    Tilde,
    AmpAmp,
    PipePipe,
    QQ,
    Question,
    QuestionDot,
    Colon,
    Eq,
    PlusEq,
    MinusEq,
    StarEq,
    PercentEq,
    StarStarEq,
    ShlEq,
    ShrEq,
    UShrEq,
    AmpEq,
    PipeEq,
    CaretEq,
    AmpAmpEq,
    PipePipeEq,
    QQEq,
    Arrow,
    Slash,
    SlashEq,
}

impl T {
    /// Text of a punctuator, for messages.
    pub fn text(self) -> &'static str {
        use T::*;
        match self {
            Eof => "end of input",
            Ident => "identifier",
            PrivateName => "private name",
            Num | BigInt => "number",
            Str => "string",
            Template => "template",
            RegExp => "regular expression",
            LBrace => "{",
            RBrace => "}",
            LParen => "(",
            RParen => ")",
            LBracket => "[",
            RBracket => "]",
            Dot => ".",
            Ellipsis => "...",
            Semi => ";",
            Comma => ",",
            Lt => "<",
            Gt => ">",
            LtEq => "<=",
            GtEq => ">=",
            EqEq => "==",
            NotEq => "!=",
            EqEqEq => "===",
            NotEqEq => "!==",
            Plus => "+",
            Minus => "-",
            Star => "*",
            Percent => "%",
            StarStar => "**",
            PlusPlus => "++",
            MinusMinus => "--",
            Shl => "<<",
            Shr => ">>",
            UShr => ">>>",
            Amp => "&",
            Pipe => "|",
            Caret => "^",
            Bang => "!",
            Tilde => "~",
            AmpAmp => "&&",
            PipePipe => "||",
            QQ => "??",
            Question => "?",
            QuestionDot => "?.",
            Colon => ":",
            Eq => "=",
            PlusEq => "+=",
            MinusEq => "-=",
            StarEq => "*=",
            PercentEq => "%=",
            StarStarEq => "**=",
            ShlEq => "<<=",
            ShrEq => ">>=",
            UShrEq => ">>>=",
            AmpEq => "&=",
            PipeEq => "|=",
            CaretEq => "^=",
            AmpAmpEq => "&&=",
            PipePipeEq => "||=",
            QQEq => "??=",
            Arrow => "=>",
            Slash => "/",
            SlashEq => "/=",
        }
    }

    /// AssignmentOperator (13.15) and `=`.
    pub fn is_assign(self) -> bool {
        use T::*;
        matches!(
            self,
            Eq | PlusEq
                | MinusEq
                | StarEq
                | PercentEq
                | StarStarEq
                | ShlEq
                | ShrEq
                | UShrEq
                | AmpEq
                | PipeEq
                | CaretEq
                | AmpAmpEq
                | PipePipeEq
                | QQEq
                | SlashEq
        )
    }
}

/// The value a token carries, when its text alone does not say it.
#[derive(Clone, Debug, PartialEq, Default)]
pub enum Value {
    #[default]
    None,
    /// An IdentifierName written with `\u` escapes: its StringValue (12.7.1).
    Name(Box<str>),
    /// The MV of a NumericLiteral (12.9.3.3), rounded to a Number.
    Number(f64),
    /// A BigInt literal's digits with separators removed, and its radix.
    BigInt(Box<str>, u32),
    /// The SV of a StringLiteral (12.9.4.2): UTF-16, lone surrogates kept.
    Str(Box<[u16]>),
    /// A template part: TV (`None` when it holds a NotEscapeSequence) and TRV (12.9.6.1).
    Template { cooked: Option<Box<[u16]>>, raw: Box<[u16]> },
    /// A regular expression literal: its body and flags as written (12.9.5).
    RegExp { body: Box<[u16]>, flags: Box<str> },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Token {
    pub kind: T,
    pub span: Span,
    /// A LineTerminator (or a comment holding one) comes between the previous token and this
    /// one: what automatic semicolon insertion (12.10) and `[no LineTerminator here]` read.
    pub nl_before: bool,
    /// An IdentifierName written with a `\u` escape: it can never be a keyword (12.7.2).
    pub escaped: bool,
    /// A legacy octal or non-octal-decimal form, forbidden in strict mode code: a
    /// LegacyOctalIntegerLiteral / NonOctalDecimalIntegerLiteral (12.9.3.1) or a
    /// LegacyOctalEscapeSequence / NonOctalDecimalEscapeSequence in a string (12.9.4.1).
    pub legacy_octal: bool,
    /// For a template part: it starts with `` ` `` (head) and ends with `` ` `` (tail).
    pub template_head: bool,
    pub template_tail: bool,
    /// For a template part: the place and message of its first NotEscapeSequence, an error
    /// unless the template is tagged (13.2.8.1).
    pub template_error: Option<(Span, &'static str)>,
    pub value: Value,
}

impl Token {
    pub fn eof(at: u32) -> Token {
        Token {
            kind: T::Eof,
            span: Span::new(at, at),
            nl_before: true,
            escaped: false,
            legacy_octal: false,
            template_head: false,
            template_tail: false,
            template_error: None,
            value: Value::None,
        }
    }

    /// The StringValue of an identifier token.
    pub fn name<'s>(&'s self, src: &'s str) -> &'s str {
        match &self.value {
            Value::Name(n) => n,
            _ => &src[self.span.start as usize..self.span.end as usize],
        }
    }
}
