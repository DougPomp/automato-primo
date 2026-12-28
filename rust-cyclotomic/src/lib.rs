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
use aprcl::{
    compute_e_and_primes, finalize_aprcl, plan_aprcl, prove_aprcl, run_jacobi_check, AprclPlan,
    AprclResult, JacobiCheckRecord,
};
use bigint::{BigUint, MontCtx};
use cert::{
    extract_array_section, extract_raw_field, extract_str_field, format_aprcl_cert,
    format_ecpp_cert, format_poly_cert, split_objects, verify_certificate_str,
    verify_ecpp_chunk_str,
};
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

fn is_negative_decimal(s: &str) -> bool {
    match s.strip_prefix('-') {
        Some(rest) => !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()),
        None => false,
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

fn aprcl_result_to_envelope(res: AprclResult) -> String {
    match res {
        AprclResult::Prime { details, cert } => format_envelope(
            "prime",
            "aprcl_jacobi",
            &details,
            None,
            "aprcl",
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
            "aprcl",
            None,
        ),
        AprclResult::Outside { details } => {
            format_envelope("outside", "fora_do_dominio", &details, None, "aprcl", None)
        }
    }
}

fn format_jacobi_record(r: &JacobiCheckRecord) -> String {
    let h_str = match r.root_h {
        Some(h) => h.to_string(),
        None => "null".to_string(),
    };
    let u_str = match r.u_neg_one {
        Some(b) => b.to_string(),
        None => "null".to_string(),
    };
    format!(
        "{{\"p\":{},\"k\":{},\"q\":{},\"extra\":{},\"root_h\":{},\"primitive\":{},\"u_neg_one\":{}}}",
        r.p, r.k, r.q, r.is_extra_lp, h_str, r.primitive, u_str
    )
}

fn parse_tasks_array(section: &str) -> Result<Vec<(u64, u32, u64)>, String> {
    let mut out = Vec::new();
    let mut rest = section;
    while let Some(start) = rest.find('[') {
        let after = &rest[start + 1..];
        let end = after
            .find(']')
            .ok_or_else(|| "']' ausente em item de tasks.".to_string())?;
        let item = &after[..end];
        let parts: Vec<&str> = item.split(',').map(|s| s.trim()).filter(|s| !s.is_empty()).collect();
        if parts.len() != 3 {
            return Err(format!("Task invalida (esperado [p,k,q]): [{}]", item));
        }
        let p: u64 = parts[0].parse().map_err(|_| "Campo 'p' invalido em task.".to_string())?;
        let k: u32 = parts[1].parse().map_err(|_| "Campo 'k' invalido em task.".to_string())?;
        let q: u64 = parts[2].parse().map_err(|_| "Campo 'q' invalido em task.".to_string())?;
        out.push((p, k, q));
        rest = &after[end + 1..];
    }
    Ok(out)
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
    if is_negative_decimal(n_str) {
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
        "aprcl" => aprcl_result_to_envelope(prove_aprcl(&n, 1)),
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
pub unsafe extern "C" fn wasm_aprcl_plan(n_ptr: *const u8, n_len: usize) -> i32 {
    let n_str = match read_utf8(n_ptr, n_len) {
        Ok(s) => s.trim(),
        Err(e) => {
            let env = format_envelope("error", "utf8", &e, None, "aprcl", None);
            set_result(format!("{{\"done\":true,\"result\":{}}}", env));
            return 1;
        }
    };
    if is_negative_decimal(n_str) {
        let env = format_envelope(
            "outside",
            "menor_que_dois",
            "A primalidade esta definida para inteiros a partir de 2.",
            None,
            "aprcl",
            None,
        );
        set_result(format!("{{\"done\":true,\"result\":{}}}", env));
        return 0;
    }
    let n = match BigUint::from_str_dec(n_str) {
        Ok(v) => v,
        Err(e) => {
            let env = format_envelope("error", "parse_n", &e, None, "aprcl", None);
            set_result(format!("{{\"done\":true,\"result\":{}}}", env));
            return 1;
        }
    };

    if n < BigUint::from_u64(2) {
        let env = format_envelope(
            "outside",
            "menor_que_dois",
            "A primalidade esta definida para inteiros a partir de 2.",
            None,
            "aprcl",
            None,
        );
        set_result(format!("{{\"done\":true,\"result\":{}}}", env));
        return 0;
    }
    if n == BigUint::from_u64(2) {
        let env = format_envelope(
            "prime",
            "dois",
            "2 eh o unico numero primo par.",
            None,
            "aprcl",
            None,
        );
        set_result(format!("{{\"done\":true,\"result\":{}}}", env));
        return 0;
    }
    if n.is_even() {
        let env = format_envelope(
            "composite",
            "par",
            "O numero eh par e maior que 2.",
            Some("2".to_string()),
            "aprcl",
            None,
        );
        set_result(format!("{{\"done\":true,\"result\":{}}}", env));
        return 0;
    }

    if let OrbitOutcome::Composite {
        layer,
        factor,
        details,
    } = observe_orbits(&n)
    {
        let env = format_envelope(
            "composite",
            layer,
            &details,
            factor.map(|f| f.to_str_dec()),
            "aprcl",
            None,
        );
        set_result(format!("{{\"done\":true,\"result\":{}}}", env));
        return 0;
    }

    match plan_aprcl(&n) {
        AprclPlan::Done(res) => {
            let env = aprcl_result_to_envelope(res);
            set_result(format!("{{\"done\":true,\"result\":{}}}", env));
        }
        AprclPlan::Ready {
            t,
            e,
            odd_qs: _,
            tasks,
            setup_ms,
        } => {
            let mut tasks_json = String::with_capacity(tasks.len() * 18 + 2);
            tasks_json.push('[');
            for (i, &(p, k, q)) in tasks.iter().enumerate() {
                if i > 0 {
                    tasks_json.push(',');
                }
                tasks_json.push_str(&format!("[{},{},{}]", p, k, q));
            }
            tasks_json.push(']');
            set_result(format!(
                "{{\"done\":false,\"n\":\"{}\",\"t\":{},\"e_bits\":{},\"setup_ms\":{:.3},\"tasks\":{}}}",
                n.to_str_dec(),
                t,
                e.bit_len(),
                setup_ms,
                tasks_json
            ));
        }
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn wasm_aprcl_jacobi_chunk(req_ptr: *const u8, req_len: usize) -> i32 {
    let req = match read_utf8(req_ptr, req_len) {
        Ok(s) => s,
        Err(e) => {
            set_result(format!(
                "{{\"composite\":false,\"error\":\"{}\"}}",
                json_escape(&e)
            ));
            return 1;
        }
    };
    let n = match extract_str_field(req, "n").and_then(|s| BigUint::from_str_dec(&s)) {
        Ok(v) => v,
        Err(e) => {
            set_result(format!(
                "{{\"composite\":false,\"error\":\"{}\"}}",
                json_escape(&e)
            ));
            return 1;
        }
    };
    let tasks = match extract_array_section(req, "tasks").and_then(parse_tasks_array) {
        Ok(v) => v,
        Err(e) => {
            set_result(format!(
                "{{\"composite\":false,\"error\":\"{}\"}}",
                json_escape(&e)
            ));
            return 1;
        }
    };

    let ctx = MontCtx::new(&n);
    let total = tasks.len() as u32;
    let mut records = Vec::with_capacity(tasks.len());
    for (idx, (p, k, q)) in tasks.into_iter().enumerate() {
        match run_jacobi_check(&n, &ctx, p, k, q, false) {
            Ok(rec) => {
                records.push(rec);
                platform::report_progress((idx + 1) as u32, total);
            }
            Err(AprclResult::Composite {
                reason,
                factor,
                details,
            }) => {
                platform::report_progress((idx + 1) as u32, total);
                set_result(format!(
                    "{{\"composite\":true,\"reason\":\"{}\",\"factor\":{},\"details\":\"{}\"}}",
                    json_escape(reason),
                    json_opt_str(factor.map(|f| f.to_str_dec()).as_deref()),
                    json_escape(&details)
                ));
                return 0;
            }
            Err(AprclResult::Outside { details }) => {
                set_result(format!(
                    "{{\"composite\":false,\"error\":\"{}\"}}",
                    json_escape(&details)
                ));
                return 1;
            }
            Err(AprclResult::Prime { .. }) => unreachable!(),
        }
    }

    let mut out = String::with_capacity(records.len() * 88 + 36);
    out.push_str("{\"composite\":false,\"records\":[");
    for (i, r) in records.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&format_jacobi_record(r));
    }
    out.push_str("]}");
    set_result(out);
    0
}

#[no_mangle]
pub unsafe extern "C" fn wasm_aprcl_finalize(req_ptr: *const u8, req_len: usize) -> i32 {
    let req = match read_utf8(req_ptr, req_len) {
        Ok(s) => s,
        Err(e) => {
            set_result(format_envelope("error", "utf8", &e, None, "aprcl", None));
            return 1;
        }
    };
    let n = match extract_str_field(req, "n").and_then(|s| BigUint::from_str_dec(&s)) {
        Ok(v) => v,
        Err(e) => {
            set_result(format_envelope("error", "parse_n", &e, None, "aprcl", None));
            return 1;
        }
    };
    let t: u64 = match extract_raw_field(req, "t").and_then(|s| {
        s.parse::<u64>()
            .map_err(|_| "Campo 't' invalido.".to_string())
    }) {
        Ok(v) => v,
        Err(e) => {
            set_result(format_envelope("error", "parse_t", &e, None, "aprcl", None));
            return 1;
        }
    };
    let setup_ms: f64 = extract_raw_field(req, "setup_ms")
        .ok()
        .and_then(|s| s.parse::<f64>().ok())
        .filter(|v| v.is_finite() && *v >= 0.0)
        .unwrap_or(0.0);
    let jacobi_ms: f64 = extract_raw_field(req, "jacobi_ms")
        .ok()
        .and_then(|s| s.parse::<f64>().ok())
        .filter(|v| v.is_finite() && *v >= 0.0)
        .unwrap_or(0.0);

    let records_sec = match extract_array_section(req, "records") {
        Ok(s) => s,
        Err(e) => {
            set_result(format_envelope(
                "error",
                "parse_records",
                &e,
                None,
                "aprcl",
                None,
            ));
            return 1;
        }
    };
    let mut records = Vec::new();
    for obj in split_objects(records_sec) {
        let parsed = (|| -> Result<JacobiCheckRecord, String> {
            let p: u64 = extract_raw_field(obj, "p")?
                .parse()
                .map_err(|_| "Campo 'p' invalido em record.".to_string())?;
            let k: u32 = extract_raw_field(obj, "k")?
                .parse()
                .map_err(|_| "Campo 'k' invalido em record.".to_string())?;
            let q: u64 = extract_raw_field(obj, "q")?
                .parse()
                .map_err(|_| "Campo 'q' invalido em record.".to_string())?;
            let is_extra_lp = extract_raw_field(obj, "extra").unwrap_or_else(|_| "false".to_string()) == "true";
            let root_h_raw = extract_raw_field(obj, "root_h")?;
            let root_h = if root_h_raw == "null" {
                None
            } else {
                Some(
                    root_h_raw
                        .parse::<usize>()
                        .map_err(|_| "Campo 'root_h' invalido em record.".to_string())?,
                )
            };
            let primitive = extract_raw_field(obj, "primitive")? == "true";
            let u_raw = extract_raw_field(obj, "u_neg_one").unwrap_or_else(|_| "null".to_string());
            let u_neg_one = match u_raw.as_str() {
                "true" => Some(true),
                "false" => Some(false),
                "null" => None,
                _ => return Err("Campo 'u_neg_one' invalido em record.".to_string()),
            };
            Ok(JacobiCheckRecord {
                p,
                k,
                q,
                is_extra_lp,
                root_h,
                primitive,
                u_neg_one,
            })
        })();
        match parsed {
            Ok(rec) => records.push(rec),
            Err(e) => {
                set_result(format_envelope(
                    "error",
                    "parse_record",
                    &e,
                    None,
                    "aprcl",
                    None,
                ));
                return 1;
            }
        }
    }

    let (e, odd_qs) = compute_e_and_primes(t);
    let res = finalize_aprcl(&n, t, &e, &odd_qs, setup_ms, jacobi_ms, records, 1);
    set_result(aprcl_result_to_envelope(res));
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

#[no_mangle]
pub unsafe extern "C" fn wasm_verify_ecpp_chunk(
    json_ptr: *const u8,
    json_len: usize,
    start_idx: usize,
    end_idx: usize,
    check_meta_and_base: i32,
) -> i32 {
    let json = match read_utf8(json_ptr, json_len) {
        Ok(s) => s,
        Err(e) => {
            set_result(format!(
                "{{\"valid\":false,\"message\":\"FALHA: {}\"}}",
                json_escape(&e)
            ));
            return 1;
        }
    };
    match verify_ecpp_chunk_str(json, start_idx, end_idx, check_meta_and_base != 0) {
        Ok((checked, steps_total, n_bits, base_bits)) => {
            let msg = if check_meta_and_base != 0 {
                format!(
                    "VALIDO [ECPP]: N ({} bits) certificado em {} passos (chunk {} validado, base {} bits provada via APR-CL).",
                    n_bits, steps_total, checked, base_bits
                )
            } else {
                format!(
                    "VALIDO [ECPP chunk]: {} de {} passos verificados.",
                    checked, steps_total
                )
            };
            set_result(format!(
                "{{\"valid\":true,\"message\":\"{}\",\"checked\":{},\"steps_total\":{},\"bits\":{},\"base_bits\":{}}}",
                json_escape(&msg),
                checked,
                steps_total,
                n_bits,
                base_bits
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
