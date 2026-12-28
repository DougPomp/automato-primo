//! Biblioteca WebAssembly pura (zero dependencias) do certificador deterministico
//! `rust-cyclotomic` (Camada 0 Orbitas + Phi_r/Lenstra + APR-CL v3 + ECPP + Auditor JSON).

#![allow(dead_code)]

mod aks_cyclotomic;
mod aprcl;
mod bigint;
mod cert;
mod ecpp;
mod hilbert_table;
mod orbits;
mod platform;

use aks_cyclotomic::{prove_polynomial, PolyMode, PolyResult};
use aprcl::{prove_aprcl, AprclResult};
use bigint::BigUint;
use cert::{format_aprcl_cert, format_ecpp_cert, format_poly_cert, verify_certificate_str};
use ecpp::{prove_ecpp, EcppResult};
use orbits::{observe_orbits, OrbitOutcome};
use std::cell::RefCell;

thread_local! {
    static RESULT_BUF: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

fn set_result(s: String) {
    RESULT_BUF.with(|buf| {
        *buf.borrow_mut() = s.into_bytes();
    });
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn json_opt_str(v: Option<&str>) -> String {
    match v {
        Some(s) => format!("\"{}\"", json_escape(s)),
        None => "null".to_string(),
    }
}

fn format_envelope(
    status: &str,
    reason: &str,
    details: &str,
    factor: Option<String>,
    method: &str,
    cert_json: Option<String>,
) -> String {
    format!(
        "{{\"status\":\"{}\",\"reason\":\"{}\",\"details\":\"{}\",\"factor\":{},\"method\":\"{}\",\"cert_json\":{}}}",
        json_escape(status),
        json_escape(reason),
        json_escape(details),
        json_opt_str(factor.as_deref()),
        json_escape(method),
        json_opt_str(cert_json.as_deref()),
    )
}

#[no_mangle]
pub extern "C" fn wasm_alloc(len: usize) -> *mut u8 {
    let mut v = Vec::<u8>::with_capacity(len.max(1));
    let ptr = v.as_mut_ptr();
    std::mem::forget(v);
    ptr
}

#[no_mangle]
pub unsafe extern "C" fn wasm_dealloc(ptr: *mut u8, len: usize) {
    if !ptr.is_null() {
        drop(Vec::from_raw_parts(ptr, 0, len.max(1)));
    }
}

#[no_mangle]
pub extern "C" fn wasm_result_ptr() -> *const u8 {
    RESULT_BUF.with(|buf| buf.borrow().as_ptr())
}

#[no_mangle]
pub extern "C" fn wasm_result_len() -> usize {
    RESULT_BUF.with(|buf| buf.borrow().len())
}

unsafe fn read_utf8<'a>(ptr: *const u8, len: usize) -> Result<&'a str, String> {
    if ptr.is_null() && len > 0 {
        return Err("Ponteiro nulo recebido pelo modulo Wasm.".to_string());
    }
    let slice = if len == 0 {
        &[]
    } else {
        std::slice::from_raw_parts(ptr, len)
    };
    std::str::from_utf8(slice).map_err(|_| "Entrada UTF-8 invalida.".to_string())
}

#[no_mangle]
pub unsafe extern "C" fn wasm_prove(
    n_ptr: *const u8,
    n_len: usize,
    m_ptr: *const u8,
    m_len: usize,
) -> i32 {
    let n_str = match read_utf8(n_ptr, n_len) {
        Ok(s) => s.trim(),
        Err(e) => {
            set_result(format_envelope("error", "utf8", &e, None, "", None));
            return 1;
        }
    };
    let method = match read_utf8(m_ptr, m_len) {
        Ok(s) => s.trim(),
        Err(e) => {
            set_result(format_envelope("error", "utf8", &e, None, "", None));
            return 1;
        }
    };
    let n = match BigUint::from_str_dec(n_str) {
        Ok(v) => v,
        Err(e) => {
            set_result(format_envelope("error", "parse_n", &e, None, method, None));
            return 1;
        }
    };

    if n < BigUint::from_u64(2) {
        set_result(format_envelope(
            "outside",
            "menor_que_dois",
            "A primalidade esta definida para inteiros a partir de 2.",
            None,
            method,
            None,
        ));
        return 0;
    }
    if n == BigUint::from_u64(2) {
        set_result(format_envelope(
            "prime",
            "dois",
            "2 eh o unico numero primo par.",
            None,
            method,
            None,
        ));
        return 0;
    }
    if n.is_even() {
        set_result(format_envelope(
            "composite",
            "par",
            "O numero eh par e maior que 2.",
            Some("2".to_string()),
            method,
            None,
        ));
        return 0;
    }

    // Camada 0: Escada ortogonal do Automato Primo (r=8 + R_D)
    if let OrbitOutcome::Composite {
        layer,
        factor,
        details,
    } = observe_orbits(&n)
    {
        set_result(format_envelope(
            "composite",
            layer,
            &details,
            factor.map(|f| f.to_str_dec()),
            method,
            None,
        ));
        return 0;
    }

    let env = match method {
        "aprcl" => match prove_aprcl(&n, 1) {
            AprclResult::Prime { details, cert } => format_envelope(
                "prime",
                "aprcl_jacobi",
                &details,
                None,
                method,
                cert.as_ref().map(format_aprcl_cert),
            ),
            AprclResult::Composite {
                reason,
                factor,
                details,
            } => format_envelope(
                "composite",
                reason,
                &details,
                factor.map(|f| f.to_str_dec()),
                method,
                None,
            ),
            AprclResult::Outside { details } => {
                format_envelope("outside", "fora_do_dominio", &details, None, method, None)
            }
        },
        "ecpp" => match prove_ecpp(&n, 1) {
            EcppResult::Prime { details, cert } => format_envelope(
                "prime",
                "ecpp_cm",
                &details,
                None,
                method,
                Some(format_ecpp_cert(&cert)),
            ),
            EcppResult::Composite { details } => {
                format_envelope("composite", "ecpp_composto", &details, None, method, None)
            }
            EcppResult::Failed { details } => {
                format_envelope("error", "ecpp_falhou", &details, None, method, None)
            }
        },
        "phi-opt" | "phi-lenstra" | "aks" => {
            let mode = match method {
                "phi-opt" => PolyMode::PhiOpt,
                "phi-lenstra" => PolyMode::PhiLenstra,
                _ => PolyMode::AksClassic,
            };
            match prove_polynomial(&n, mode, 1) {
                PolyResult::Prime { details, cert, .. } => format_envelope(
                    "prime",
                    "poly_cert",
                    &details,
                    None,
                    method,
                    cert.as_ref().map(format_poly_cert),
                ),
                PolyResult::Composite {
                    reason,
                    factor,
                    details,
                    ..
                } => format_envelope(
                    "composite",
                    reason,
                    &details,
                    factor.map(|f| f.to_str_dec()),
                    method,
                    None,
                ),
                PolyResult::Outside { details } => {
                    format_envelope("outside", "fora_do_dominio", &details, None, method, None)
                }
            }
        }
        other => format_envelope(
            "error",
            "metodo_invalido",
            &format!("Metodo desconhecido: {}", other),
            None,
            other,
            None,
        ),
    };

    set_result(env);
    0
}

#[no_mangle]
pub unsafe extern "C" fn wasm_verify(json_ptr: *const u8, json_len: usize) -> i32 {
    let json = match read_utf8(json_ptr, json_len) {
        Ok(s) => s,
        Err(e) => {
            set_result(format!(
                "{{\"valid\":false,\"message\":\"{}\"}}",
                json_escape(&e)
            ));
            return 1;
        }
    };
    match verify_certificate_str(json, 1) {
        Ok(msg) => {
            set_result(format!(
                "{{\"valid\":true,\"message\":\"{}\"}}",
                json_escape(&msg)
            ));
            0
        }
        Err(err) => {
            set_result(format!(
                "{{\"valid\":false,\"message\":\"{}\"}}",
                json_escape(&err)
            ));
            1
        }
    }
}
