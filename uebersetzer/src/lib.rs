//! Der OIDA-Compiler.
//!
//! Die Phasen, in dieser Reihenfolge:
//!
//! 1. [`woerterbuch`]: welche Dialekt-Wörter für welches Schlüsselwort stehen
//! 2. [`lexer`]: Quelltext -> Tokens
//! 3. [`parser`]: Tokens -> Syntaxbaum ([`ast`])
//! 4. [`typen`]: Typprüfung mit Typerkennung
//! 5. [`irgen`]: Syntaxbaum -> LLVM-IR als Text
//! 6. [`treiber`]: ruft `clang` auf und macht daraus die `.exe`
//!
//! Daneben gibt es [`editor`]: die Schnittstelle für die VS-Code-Erweiterung.

pub mod ast;
pub mod debug;
pub mod editor;
pub mod fehler;
pub mod format;
pub mod irgen;
pub mod lexer;
pub mod lsp;
pub mod pakete;
pub mod parser;
pub mod sha256;
pub mod teilen;
pub mod testlauf;
pub mod treiber;
pub mod typen;
pub mod woerterbuch;
