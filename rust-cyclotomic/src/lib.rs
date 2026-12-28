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

use aks_cyclotomic::{is_small_prime, prove_polynomial, PolyMode, PolyResult};
use aprcl::{
    compute_e_and_primes, finalize_aprcl, plan_aprcl, prime_factors_u64, prove_aprcl,
    run_jacobi_check, AprclPlan, AprclResult, JacobiCheckRecord,
};
use bigint::{BigUint, MontCtx};
use cert::{
    format_aprcl_cert, format_ecpp_cert, format_poly_cert, get_array_items, get_raw_field,
    get_str_field, parse_json_array_items, parse_json_object_fields, verify_aprcl_chunk_str,
    verify_certificate_str, verify_ecpp_chunk_str,
};
use ecpp::{prove_ecpp, EcppResult};
use orbits::{observe_orbits, OrbitOutcome};
use std::cell::RefCell;
use std::collections::HashSet;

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

fn parse_tasks_items(items: &[&str]) -> Result<Vec<(u64, u32, u64)>, String> {
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let parts = parse_json_array_items(item)?;
        if parts.len() != 3 {
            return Err(format!("Task invalida (esperado [p,k,q]): {}", item));
        }
        let p: u64 = parts[0]
            .trim()
            .parse()
            .map_err(|_| "Campo 'p' invalido em task.".to_string())?;
        let k: u32 = parts[1]
            .trim()
            .parse()
            .map_err(|_| "Campo 'k' invalido em task.".to_string())?;
        let q: u64 = parts[2]
            .trim()
            .parse()
            .map_err(|_| "Campo 'q' invalido em task.".to_string())?;
        out.push((p, k, q));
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
    let fields = match parse_json_object_fields(req) {
        Ok(v) => v,
        Err(e) => {
            set_result(format!(
                "{{\"composite\":false,\"error\":\"{}\"}}",
                json_escape(&e)
            ));
            return 1;
        }
    };
    let n = match get_str_field(&fields, "n").and_then(|s| BigUint::from_str_dec(&s)) {
        Ok(v) => v,
        Err(e) => {
            set_result(format!(
                "{{\"composite\":false,\"error\":\"{}\"}}",
                json_escape(&e)
            ));
            return 1;
        }
    };
    let tasks = match get_array_items(&fields, "tasks").and_then(|it| parse_tasks_items(&it)) {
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
    let fields = match parse_json_object_fields(req) {
        Ok(v) => v,
        Err(e) => {
            set_result(format_envelope("error", "parse_json", &e, None, "aprcl", None));
            return 1;
        }
    };
    let n = match get_str_field(&fields, "n").and_then(|s| BigUint::from_str_dec(&s)) {
        Ok(v) => v,
        Err(e) => {
            set_result(format_envelope("error", "parse_n", &e, None, "aprcl", None));
            return 1;
        }
    };
    if n < BigUint::from_u64(3) || n.is_even() {
        set_result(format_envelope(
            "error",
            "invalid_n",
            "N invalido em wasm_aprcl_finalize (deve ser impar >= 3).",
            None,
            "aprcl",
            None,
        ));
        return 1;
    }
    if let Some((base, exp)) = n.is_perfect_power() {
        set_result(format_envelope(
            "composite",
            "potencia_perfeita",
            &format!("N = {}^{}", base, exp),
            Some(base.to_str_dec()),
            "aprcl",
            None,
        ));
        return 0;
    }
    let t: u64 = match get_raw_field(&fields, "t").and_then(|s| {
        s.parse::<u64>()
            .map_err(|_| "Campo 't' invalido.".to_string())
    }) {
        Ok(v) => v,
        Err(e) => {
            set_result(format_envelope("error", "parse_t", &e, None, "aprcl", None));
            return 1;
        }
    };
    let (e, odd_qs) = compute_e_and_primes(t);
    if e.sqr() <= n {
        set_result(format_envelope(
            "error",
            "invalid_t",
            &format!(
                "FALHA: e(t)^2 nao supera N para t={} (e tem {} bits, N tem {} bits).",
                t,
                e.bit_len(),
                n.bit_len()
            ),
            None,
            "aprcl",
            None,
        ));
        return 1;
    }
    let te = BigUint::from_u64(t).mul(&e);
    let g = BigUint::gcd(&te, &n);
    if !g.is_one() {
        set_result(format_envelope(
            "error",
            "invalid_te_gcd",
            &format!("FALHA: MDC(t*e(t), N) = {} != 1.", g),
            None,
            "aprcl",
            None,
        ));
        return 1;
    }
    let setup_ms: f64 = get_raw_field(&fields, "setup_ms")
        .ok()
        .and_then(|s| s.parse::<f64>().ok())
        .filter(|v| v.is_finite() && *v >= 0.0)
        .unwrap_or(0.0);
    let jacobi_ms: f64 = get_raw_field(&fields, "jacobi_ms")
        .ok()
        .and_then(|s| s.parse::<f64>().ok())
        .filter(|v| v.is_finite() && *v >= 0.0)
        .unwrap_or(0.0);

    let record_items = match get_array_items(&fields, "records") {
        Ok(s) => s,
        Err(err) => {
            set_result(format_envelope(
                "error",
                "parse_records",
                &err,
                None,
                "aprcl",
                None,
            ));
            return 1;
        }
    };
    let mut records = Vec::with_capacity(record_items.len());
    let mut seen_pairs: HashSet<(u64, u32, u64)> = HashSet::with_capacity(record_items.len());
    for obj in record_items {
        let parsed = (|| -> Result<JacobiCheckRecord, String> {
            let rf = parse_json_object_fields(obj)?;
            let p: u64 = get_raw_field(&rf, "p")?
                .parse()
                .map_err(|_| "Campo 'p' invalido em record.".to_string())?;
            let k: u32 = get_raw_field(&rf, "k")?
                .parse()
                .map_err(|_| "Campo 'k' invalido em record.".to_string())?;
            let q: u64 = get_raw_field(&rf, "q")?
                .parse()
                .map_err(|_| "Campo 'q' invalido em record.".to_string())?;
            if !is_small_prime(p) || !is_small_prime(q) || k == 0 {
                return Err(format!("Parametros invalidos em record ({},{},{}).", p, k, q));
            }
            let pk = p.checked_pow(k).ok_or("Overflow em p^k.")?;
            if (q - 1) % pk != 0 || ((q - 1) / pk) % p == 0 {
                return Err(format!("{}^{} nao divide exatamente q-1={}.", p, k, q - 1));
            }
            if !seen_pairs.insert((p, k, q)) {
                return Err(format!("Record duplicado ({},{},{}).", p, k, q));
            }
            let is_extra_lp = match rf.get("extra").copied().unwrap_or("false") {
                "true" => true,
                "false" => false,
                _ => return Err("Campo 'extra' invalido em record.".to_string()),
            };
            let root_h_raw = get_raw_field(&rf, "root_h")?;
            let root_h = if root_h_raw == "null" {
                None
            } else {
                Some(
                    root_h_raw
                        .parse::<usize>()
                        .map_err(|_| "Campo 'root_h' invalido em record.".to_string())?,
                )
            };
            let primitive = match get_raw_field(&rf, "primitive")? {
                "true" => true,
                "false" => false,
                _ => return Err("Campo 'primitive' invalido em record.".to_string()),
            };
            let u_raw = rf.get("u_neg_one").copied().unwrap_or("null");
            let u_neg_one = match u_raw {
                "true" => Some(true),
                "false" => Some(false),
                "null" => None,
                _ => return Err("Campo 'u_neg_one' invalido em record.".to_string()),
            };
            if primitive {
                if p == 2 && k == 1 && ((n.limbs[0] & 3) != 1 || u_neg_one != Some(true)) {
                    return Err(format!(
                        "Record inconsistente: primitive=true para (2,1,{}) exige N≡1(mod 4) e u_neg_one=true.",
                        q
                    ));
                }
                if p == 2 && k >= 2 && u_neg_one != Some(true) {
                    return Err(format!(
                        "Record inconsistente: primitive=true para (2,{},{}) exige u_neg_one=true.",
                        k, q
                    ));
                }
                if p > 2 && root_h.is_some_and(|h| (h as u64) % p == 0) {
                    return Err(format!(
                        "Record inconsistente: primitive=true para ({},{},{}) com root_h multiplo de p.",
                        p, k, q
                    ));
                }
            }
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
            Err(err) => {
                set_result(format_envelope(
                    "error",
                    "parse_record",
                    &err,
                    None,
                    "aprcl",
                    None,
                ));
                return 1;
            }
        }
    }

    // Garante cobertura completa de todos os pares obrigatorios (p^k || q-1, q) para q | e(t)
    for &q in &odd_qs {
        for (p, k) in prime_factors_u64(q - 1) {
            if !seen_pairs.contains(&(p, k, q)) {
                set_result(format_envelope(
                    "error",
                    "missing_record",
                    &format!(
                        "FALHA: par obrigatorio (p={}, k={}, q={}) ausente em wasm_aprcl_finalize.",
                        p, k, q
                    ),
                    None,
                    "aprcl",
                    None,
                ));
                return 1;
            }
        }
    }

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
pub unsafe extern "C" fn wasm_verify_aprcl_chunk(
    json_ptr: *const u8,
    json_len: usize,
    start_idx: usize,
    end_idx: usize,
    check_meta_and_step5: i32,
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
    match verify_aprcl_chunk_str(json, start_idx, end_idx, check_meta_and_step5 != 0) {
        Ok((checked, checks_total, n_bits, t, e_bits)) => {
            let msg = if check_meta_and_step5 != 0 {
                format!(
                    "VALIDO [APR-CL]: N ({} bits) certificado com t={}, e(t)={} bits (chunk {} de {} somas + Passo 5 validados).",
                    n_bits, t, e_bits, checked, checks_total
                )
            } else {
                format!(
                    "VALIDO [APR-CL chunk]: {} de {} somas verificadas.",
                    checked, checks_total
                )
            };
            set_result(format!(
                "{{\"valid\":true,\"message\":\"{}\",\"checked\":{},\"checks_total\":{},\"bits\":{},\"t\":{},\"e_bits\":{}}}",
                json_escape(&msg),
                checked,
                checks_total,
                n_bits,
                t,
                e_bits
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

#[cfg(test)]
mod abi_security_tests {
    use super::*;

    fn call_finalize_str(req: &str) -> (i32, String) {
        let bytes = req.as_bytes();
        let rc = unsafe { wasm_aprcl_finalize(bytes.as_ptr(), bytes.len()) };
        let out = RESULT_BUF.with(|buf| String::from_utf8(buf.borrow().clone()).unwrap());
        (rc, out)
    }

    #[test]
    fn test_poc4_poc5_ecpp_chunk_rejections() {
        // PoC4: steps vazio com check_meta_and_base = false
        let empty = r#"{"schema":"fake","method":"ecpp","steps":[]}"#;
        assert!(verify_ecpp_chunk_str(empty, 0, 10, false).is_err());

        // PoC5: intervalo invertido / fora de faixa
        let cert_json = include_str!("../certs/prime_1024b_ecpp.json");
        assert!(verify_ecpp_chunk_str(cert_json, 99, 5, false).is_err());
        assert!(verify_ecpp_chunk_str(cert_json, 0, 999, false).is_err());
        assert!(verify_ecpp_chunk_str(cert_json, 10, 10, false).is_err());
        // Intervalo valido passa
        assert!(verify_ecpp_chunk_str(cert_json, 0, 1, true).is_ok());
    }

    #[test]
    fn test_poc6_json_top_level_and_duplicates() {
        let cert_128 = include_str!("../certs/prime_128b_ecpp.json");
        let parsed = parse_json_object_fields(cert_128).unwrap();
        let steps_raw = *parsed.get("steps").unwrap();
        let base_raw = *parsed.get("base_prime").unwrap();
        // PoC6: "n": "91" no nivel raiz APOS "steps" deve ser rejeitado
        let reordered = format!(
            "{{\"schema\":\"automato-primo-cert-v1\",\"method\":\"ecpp\",\"steps\":{},\"base_prime\":{},\"n\":\"91\"}}",
            steps_raw, base_raw
        );
        assert!(verify_certificate_str(&reordered, 1).is_err());

        // Chaves duplicadas devem ser rejeitadas
        let dup = r#"{"schema":"automato-primo-cert-v1","schema":"automato-primo-cert-v1","method":"ecpp"}"#;
        assert!(parse_json_object_fields(dup).is_err());
    }

    #[test]
    fn test_poc7_poc8_aprcl_finalize_hardening() {
        // PoC7: composto 60b com t=2 e record forjado primitive:true
        let comp60 = (1000000007u64 as u128 * 1000000009u64 as u128).to_string();
        let req7 = format!(
            "{{\"n\":\"{}\",\"t\":2,\"setup_ms\":0.1,\"jacobi_ms\":0.1,\"records\":[{{\"p\":2,\"k\":1,\"q\":3,\"extra\":false,\"root_h\":null,\"primitive\":true,\"u_neg_one\":true}}]}}",
            comp60
        );
        let (rc7, out7) = call_finalize_str(&req7);
        assert_eq!(rc7, 1, "PoC7 deveria falhar: {}", out7);

        // PoC8: n=91 com t=2 e record forjado
        let req8 = r#"{"n":"91","t":2,"setup_ms":0.1,"jacobi_ms":0.1,"records":[{"p":2,"k":1,"q":3,"extra":false,"root_h":null,"primitive":true,"u_neg_one":true}]}"#;
        let (rc8, out8) = call_finalize_str(req8);
        assert_eq!(rc8, 1, "PoC8 deveria falhar: {}", out8);

        // Par obrigatorio faltando (t=2520 em 256b com records=[])
        let p256 = "115792089237316195423570985008687907853269984665640564039457584007913129639747";
        let req_miss = format!(
            "{{\"n\":\"{}\",\"t\":2520,\"setup_ms\":0.1,\"jacobi_ms\":0.1,\"records\":[]}}",
            p256
        );
        let (rc_m, out_m) = call_finalize_str(&req_miss);
        assert_eq!(rc_m, 1, "records vazio deveria falhar: {}", out_m);
    }

    #[test]
    fn test_phi_opt_duplicate_bases_rejected() {
        let n = BigUint::from_str_dec("2147483647").unwrap();
        let cert = match prove_polynomial(&n, PolyMode::PhiOpt, 4) {
            PolyResult::Prime { cert: Some(c), .. } => c,
            other => panic!("Esperava primo phi-opt: {:?}", other),
        };
        let json = format_poly_cert(&cert);
        assert!(verify_certificate_str(&json, 1).is_ok());
        // Duplica primeira base "1" -> "2"
        let dup = json.replacen("\"bases\": [\"1\", \"2\"", "\"bases\": [\"2\", \"2\"", 1);
        assert_ne!(dup, json);
        assert!(verify_certificate_str(&dup, 1).is_err());
    }

    #[test]
    fn test_aprcl_verify_chunk_partitioned_and_tamper() {
        let json = include_str!("../certs/prime_256b_aprcl.json");
        let fields = parse_json_object_fields(json).unwrap();
        let total = get_array_items(&fields, "checks").unwrap().len();
        assert!(total >= 16);
        let step = total.div_ceil(4);
        let mut checked_sum = 0usize;
        for i in 0..4 {
            let s = i * step;
            let e = ((i + 1) * step).min(total);
            let (chk, tot, bits, _t, _eb) =
                verify_aprcl_chunk_str(json, s, e, i == 0).expect("chunk valido");
            assert_eq!(tot, total);
            assert_eq!(bits, 256);
            checked_sum += chk;
        }
        assert_eq!(checked_sum, total);

        // Intervalos invalidos
        assert!(verify_aprcl_chunk_str(json, 10, 5, false).is_err());
        assert!(verify_aprcl_chunk_str(json, 0, total + 1, false).is_err());

        // Adulteracao de 1 check eh rejeitada pelo chunk que o contem
        let bad = json.replacen("\"root_h\": 3", "\"root_h\": 4", 1);
        let mut rejected = false;
        for i in 0..4 {
            let s = i * step;
            let e = ((i + 1) * step).min(total);
            if verify_aprcl_chunk_str(&bad, s, e, i == 0).is_err() {
                rejected = true;
                break;
            }
        }
        assert!(rejected, "Adulteracao APR-CL deveria ser rejeitada!");
    }

    #[test]
    fn test_ecpp_empty_large_base_rejected() {
        let p256 = "115792089237316195423570985008687907853269984665640564039457584007913129639747";
        let empty_big = format!(
            "{{\"schema\":\"automato-primo-cert-v1\",\"method\":\"ecpp\",\"n\":\"{}\",\"base_prime\":\"{}\",\"steps\":[]}}",
            p256, p256
        );
        assert!(verify_ecpp_chunk_str(&empty_big, 0, 0, true).is_err());
        assert!(verify_certificate_str(&empty_big, 1).is_err());
    }
}
