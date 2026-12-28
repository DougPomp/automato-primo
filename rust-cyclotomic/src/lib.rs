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
mod special;
mod weber_table;

use aks_cyclotomic::{is_small_prime, prove_polynomial, PolyMode, PolyResult};
use aprcl::{
    compute_e_and_primes, finalize_aprcl, plan_aprcl, prime_factors_u64, prove_aprcl,
    run_jacobi_check, verify_trial_powers_range, AprclCertData, AprclPlan, AprclResult,
    AprclTimings, JacobiCheckRecord,
};
use bigint::{BigUint, MontCtx};
use cert::{
    format_aprcl_cert, format_ecpp_cert, format_poly_cert, format_special_cert, get_array_items,
    get_raw_field, get_str_field, parse_json_array_items, parse_json_object_fields,
    verify_aprcl_chunk_ex_str, verify_aprcl_chunk_str, verify_aprcl_step5_chunk_str,
    verify_certificate_str, verify_ecpp_chunk_str,
};
use ecpp::{
    disc_entry_deg, ecpp_build_step_from_candidates, ecpp_search_chunk, is_probable_prime_mr,
    prove_ecpp, total_discriminants, verify_ecpp_step, EcppCertData, EcppResult, EcppStep,
};
use orbits::{observe_orbits, OrbitOutcome};
use special::{prove_special, SpecialResult};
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

    if method == "special" {
        let env = match prove_special(&n) {
            SpecialResult::Prime { details, cert } => format_envelope(
                "prime",
                match cert.form.kind_str() {
                    "mersenne" => "special_mersenne",
                    "proth" => "special_proth",
                    "pepin" => "special_pepin",
                    _ => "special_llr",
                },
                &details,
                None,
                method,
                Some(format_special_cert(&cert)),
            ),
            SpecialResult::Composite { details } => {
                format_envelope("composite", "special_composto", &details, None, method, None)
            }
            SpecialResult::NotSpecial => format_envelope(
                "outside",
                "nao_especial",
                "N nao pertence a uma forma especial suportada (Mersenne, Proth, Pepin ou LLR).",
                None,
                method,
                None,
            ),
        };
        set_result(env);
        return 0;
    }

    // Camada 0: Escada ortogonal do Automato Primo (r=8 + R_D)
    if n.bit_len() <= 4096 {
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

    // Se step5_ranges foi fornecido, valida cobertura contigua/completa de [1, t)
    if let Some(ranges_raw) = fields.get("step5_ranges").copied() {
        let range_items = match parse_json_array_items(ranges_raw) {
            Ok(v) if !v.is_empty() => v,
            _ => {
                set_result(format_envelope(
                    "error",
                    "invalid_step5_ranges",
                    "FALHA: step5_ranges invalido ou vazio.",
                    None,
                    "aprcl",
                    None,
                ));
                return 1;
            }
        };
        let mut ranges: Vec<(u64, u64)> = Vec::with_capacity(range_items.len());
        for item in range_items {
            let parts = match parse_json_array_items(item) {
                Ok(p) if p.len() == 2 => p,
                _ => {
                    set_result(format_envelope(
                        "error",
                        "invalid_step5_ranges",
                        "FALHA: item invalido em step5_ranges.",
                        None,
                        "aprcl",
                        None,
                    ));
                    return 1;
                }
            };
            let s = match parts[0].trim().parse::<u64>() {
                Ok(v) => v,
                Err(_) => {
                    set_result(format_envelope(
                        "error",
                        "invalid_step5_ranges",
                        "FALHA: start invalido em step5_ranges.",
                        None,
                        "aprcl",
                        None,
                    ));
                    return 1;
                }
            };
            let end = match parts[1].trim().parse::<u64>() {
                Ok(v) => v,
                Err(_) => {
                    set_result(format_envelope(
                        "error",
                        "invalid_step5_ranges",
                        "FALHA: end invalido em step5_ranges.",
                        None,
                        "aprcl",
                        None,
                    ));
                    return 1;
                }
            };
            if s < 1 || s >= end || end > t {
                set_result(format_envelope(
                    "error",
                    "invalid_step5_ranges",
                    &format!("FALHA: faixa [{}, {}) fora de [1, {}).", s, end, t),
                    None,
                    "aprcl",
                    None,
                ));
                return 1;
            }
            ranges.push((s, end));
        }
        ranges.sort_unstable();
        let mut covered = 1u64;
        for &(s, end) in &ranges {
            if s > covered {
                set_result(format_envelope(
                    "error",
                    "incomplete_step5_ranges",
                    &format!("FALHA: lacuna em step5_ranges antes de {}.", s),
                    None,
                    "aprcl",
                    None,
                ));
                return 1;
            }
            if end > covered {
                covered = end;
            }
        }
        if covered != t {
            set_result(format_envelope(
                "error",
                "incomplete_step5_ranges",
                &format!("FALHA: step5_ranges cobriu ate {}, esperado {}.", covered, t),
                None,
                "aprcl",
                None,
            ));
            return 1;
        }
        let step5_ms: f64 = get_raw_field(&fields, "step5_ms")
            .ok()
            .and_then(|s| s.parse::<f64>().ok())
            .filter(|v| v.is_finite() && *v >= 0.0)
            .unwrap_or(0.0);

        // Executa Passo 4 (lp_extra) reusando finalize_aprcl? Nao, Passo 5 ja veio validado.
        // Roda apenas Passo 4 via helper interno usando run_jacobi_check.
        let ctx = MontCtx::new(&n);
        let p_factors_of_t: Vec<u64> = prime_factors_u64(t).into_iter().map(|(p, _)| p).collect();
        let mut lp: std::collections::HashMap<u64, bool> = std::collections::HashMap::new();
        for &p in &p_factors_of_t {
            let fast_ok = p >= 3
                && !n
                    .mod_pow(&BigUint::from_u64(p - 1), &BigUint::from_u64(p * p))
                    .is_one();
            lp.insert(p, fast_ok);
        }
        let mut tested_qs: HashSet<u64> = odd_qs.iter().copied().collect();
        for rec in &records {
            tested_qs.insert(rec.q);
            if rec.primitive {
                if let Some(entry) = lp.get_mut(&rec.p) {
                    *entry = true;
                }
            }
        }
        let t_lp = platform::Timer::now();
        for &p in &p_factors_of_t {
            if *lp.get(&p).unwrap_or(&false) {
                continue;
            }
            let mut found = false;
            let mut step = 1u64;
            let mut checked_extra = 0u64;
            while checked_extra < 128 {
                let q = step * (if p == 2 { 2 } else { 2 * p }) + 1;
                step += 1;
                if !is_small_prime(q) || tested_qs.contains(&q) || n == BigUint::from_u64(q) {
                    continue;
                }
                if n.rem_u64(q) == 0 {
                    set_result(aprcl_result_to_envelope(AprclResult::Composite {
                        reason: "divisor_q_extra",
                        factor: Some(BigUint::from_u64(q)),
                        details: format!("Primo auxiliar q={} divide N.", q),
                    }));
                    return 0;
                }
                let mut k = 0u32;
                let mut tmp = q - 1;
                while tmp % p == 0 {
                    tmp /= p;
                    k += 1;
                }
                if k == 0 {
                    continue;
                }
                if p == 2 && bigint::jacobi_symbol(q as i64, &n) != -1 {
                    continue;
                }
                checked_extra += 1;
                tested_qs.insert(q);
                match run_jacobi_check(&n, &ctx, p, k, q, true) {
                    Ok(rec) => {
                        let ok = rec.primitive;
                        records.push(rec);
                        if ok {
                            lp.insert(p, true);
                            found = true;
                            break;
                        }
                    }
                    Err(comp) => {
                        set_result(aprcl_result_to_envelope(comp));
                        return 0;
                    }
                }
            }
            if !found {
                set_result(aprcl_result_to_envelope(AprclResult::Outside {
                    details: format!(
                        "Nao foi possivel satisfazer lp[{}] apos 128 primos auxiliares.",
                        p
                    ),
                }));
                return 0;
            }
        }
        let lp_extra_ms = t_lp.elapsed_ms();
        records.sort_by_key(|r| (r.is_extra_lp, r.p, r.q, r.k));
        let total_ms = setup_ms + jacobi_ms + lp_extra_ms + step5_ms;
        let lp_vec: Vec<(u64, bool)> = p_factors_of_t
            .iter()
            .map(|&p| (p, *lp.get(&p).unwrap_or(&false)))
            .collect();
        let cert = AprclCertData {
            n: n.clone(),
            t,
            e_bits: e.bit_len(),
            checks: records,
            lp_satisfied: lp_vec,
            trial_powers_checked: t - 1,
            timings: AprclTimings {
                setup_ms,
                jacobi_ms,
                lp_extra_ms,
                step5_ms,
                total_ms,
            },
        };
        let fmt_ms = |ms: f64| -> String {
            if ms >= 10.0 {
                format!("{:.1}ms", ms)
            } else if ms >= 0.1 {
                format!("{:.2}ms", ms)
            } else {
                format!("{:.3}ms", ms)
            }
        };
        let details = format!(
            "Primo certificado incondicionalmente via APR-CL (t={}, e(t)={} bits, {} somas; setup={} jacobi={} lp={} step5={}).",
            t,
            cert.e_bits,
            cert.checks.len(),
            fmt_ms(setup_ms),
            fmt_ms(jacobi_ms),
            fmt_ms(lp_extra_ms),
            fmt_ms(step5_ms)
        );
        set_result(aprcl_result_to_envelope(AprclResult::Prime {
            details,
            cert: Some(cert),
        }));
        return 0;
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
pub unsafe extern "C" fn wasm_aprcl_step5_chunk(req_ptr: *const u8, req_len: usize) -> i32 {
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
        Ok(v) if v >= BigUint::from_u64(3) && !v.is_even() => v,
        _ => {
            set_result("{\"composite\":false,\"error\":\"N invalido em step5_chunk.\"}".to_string());
            return 1;
        }
    };
    let t: u64 = match get_raw_field(&fields, "t").and_then(|s| s.parse().map_err(|_| "t invalido".to_string())) {
        Ok(v) if v >= 2 => v,
        _ => {
            set_result("{\"composite\":false,\"error\":\"t invalido em step5_chunk.\"}".to_string());
            return 1;
        }
    };
    let start_i: u64 = match get_raw_field(&fields, "start_i").and_then(|s| s.parse().map_err(|_| "start_i invalido".to_string())) {
        Ok(v) => v,
        Err(e) => {
            set_result(format!("{{\"composite\":false,\"error\":\"{}\"}}", json_escape(&e)));
            return 1;
        }
    };
    let end_i: u64 = match get_raw_field(&fields, "end_i").and_then(|s| s.parse().map_err(|_| "end_i invalido".to_string())) {
        Ok(v) => v,
        Err(e) => {
            set_result(format!("{{\"composite\":false,\"error\":\"{}\"}}", json_escape(&e)));
            return 1;
        }
    };
    if start_i < 1 || start_i >= end_i || end_i > t {
        set_result(format!(
            "{{\"composite\":false,\"error\":\"Intervalo invalido [{}, {}) para t={}.\"}}",
            start_i, end_i, t
        ));
        return 1;
    }
    let (e, _) = compute_e_and_primes(t);
    match verify_trial_powers_range(&n, t, &e, start_i, end_i, true) {
        Some((i, f)) => {
            set_result(format!(
                "{{\"composite\":true,\"i\":{},\"factor\":\"{}\",\"start_i\":{},\"end_i\":{}}}",
                i,
                f.to_str_dec(),
                start_i,
                end_i
            ));
        }
        None => {
            set_result(format!(
                "{{\"composite\":false,\"start_i\":{},\"end_i\":{}}}",
                start_i, end_i
            ));
        }
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn wasm_verify_aprcl_step5_chunk(
    json_ptr: *const u8,
    json_len: usize,
    start_i: u32,
    end_i: u32,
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
    match verify_aprcl_step5_chunk_str(json, start_i as u64, end_i as u64) {
        Ok((s, e, t)) => {
            set_result(format!(
                "{{\"valid\":true,\"message\":\"VALIDO [APR-CL Passo 5]: [{}, {}) de {} verificado.\",\"start_i\":{},\"end_i\":{},\"t\":{}}}",
                s, e, t, s, e, t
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
pub unsafe extern "C" fn wasm_verify_aprcl_chunk_ex(
    json_ptr: *const u8,
    json_len: usize,
    start_idx: usize,
    end_idx: usize,
    check_meta: i32,
    run_step5: i32,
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
    match verify_aprcl_chunk_ex_str(json, start_idx, end_idx, check_meta != 0, run_step5 != 0) {
        Ok((checked, checks_total, n_bits, t, e_bits)) => {
            let msg = if check_meta != 0 {
                format!(
                    "VALIDO [APR-CL]: N ({} bits) certificado com t={}, e(t)={} bits (chunk {} de {} somas{}).",
                    n_bits,
                    t,
                    e_bits,
                    checked,
                    checks_total,
                    if run_step5 != 0 { " + Passo 5" } else { "" }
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
pub unsafe extern "C" fn wasm_ecpp_preflight(n_ptr: *const u8, n_len: usize) -> i32 {
    let n_str = match read_utf8(n_ptr, n_len) {
        Ok(s) => s.trim(),
        Err(e) => {
            let env = format_envelope("error", "utf8", &e, None, "ecpp", None);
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
            "ecpp",
            None,
        );
        set_result(format!("{{\"done\":true,\"result\":{}}}", env));
        return 0;
    }
    let n = match BigUint::from_str_dec(n_str) {
        Ok(v) => v,
        Err(e) => {
            let env = format_envelope("error", "parse_n", &e, None, "ecpp", None);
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
            "ecpp",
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
            "ecpp",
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
            "ecpp",
            None,
        );
        set_result(format!("{{\"done\":true,\"result\":{}}}", env));
        return 0;
    }
    if n.bit_len() <= 4096 {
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
                "ecpp",
                None,
            );
            set_result(format!("{{\"done\":true,\"result\":{}}}", env));
            return 0;
        }
    }
    if let Some((base, exp)) = n.is_perfect_power() {
        let env = format_envelope(
            "composite",
            "potencia_perfeita",
            &format!("N = {}^{}", base, exp),
            Some(base.to_str_dec()),
            "ecpp",
            None,
        );
        set_result(format!("{{\"done\":true,\"result\":{}}}", env));
        return 0;
    }
    if !is_probable_prime_mr(&n) {
        let env = format_envelope(
            "composite",
            "ecpp_composto",
            "N falhou no pre-filtro Miller-Rabin.",
            None,
            "ecpp",
            None,
        );
        set_result(format!("{{\"done\":true,\"result\":{}}}", env));
        return 0;
    }
    if n.bit_len() <= 64 {
        let env = match prove_aprcl(&n, 1) {
            AprclResult::Prime { .. } => {
                let cert = EcppCertData {
                    n: n.clone(),
                    steps: Vec::new(),
                    base_prime: n.clone(),
                    prove_ms: 0.1,
                };
                format_envelope(
                    "prime",
                    "ecpp_cm",
                    &format!("Base prima {} bits certificada diretamente via APR-CL.", n.bit_len()),
                    None,
                    "ecpp",
                    Some(format_ecpp_cert(&cert)),
                )
            }
            AprclResult::Composite {
                reason,
                factor,
                details,
            } => format_envelope(
                "composite",
                reason,
                &details,
                factor.map(|f| f.to_str_dec()),
                "ecpp",
                None,
            ),
            AprclResult::Outside { details } => {
                format_envelope("outside", "fora_do_dominio", &details, None, "ecpp", None)
            }
        };
        set_result(format!("{{\"done\":true,\"result\":{}}}", env));
        return 0;
    }

    set_result(format!(
        "{{\"done\":false,\"n\":\"{}\",\"bits\":{},\"total_discs\":{}}}",
        n.to_str_dec(),
        n.bit_len(),
        total_discriminants()
    ));
    0
}

#[no_mangle]
pub unsafe extern "C" fn wasm_ecpp_search_chunk(req_ptr: *const u8, req_len: usize) -> i32 {
    let req = match read_utf8(req_ptr, req_len) {
        Ok(s) => s,
        Err(e) => {
            set_result(format!("{{\"error\":\"{}\"}}", json_escape(&e)));
            return 1;
        }
    };
    let fields = match parse_json_object_fields(req) {
        Ok(v) => v,
        Err(e) => {
            set_result(format!("{{\"error\":\"{}\"}}", json_escape(&e)));
            return 1;
        }
    };
    let n = match get_str_field(&fields, "n").and_then(|s| BigUint::from_str_dec(&s)) {
        Ok(v) if v >= BigUint::from_u64(3) && !v.is_even() => v,
        _ => {
            set_result("{\"error\":\"N invalido em wasm_ecpp_search_chunk.\"}".to_string());
            return 1;
        }
    };
    let start_idx: usize = match get_raw_field(&fields, "start_idx")
        .and_then(|s| s.parse().map_err(|_| "start_idx invalido".to_string()))
    {
        Ok(v) => v,
        Err(e) => {
            set_result(format!("{{\"error\":\"{}\"}}", json_escape(&e)));
            return 1;
        }
    };
    let end_idx: usize = match get_raw_field(&fields, "end_idx")
        .and_then(|s| s.parse().map_err(|_| "end_idx invalido".to_string()))
    {
        Ok(v) => v,
        Err(e) => {
            set_result(format!("{{\"error\":\"{}\"}}", json_escape(&e)));
            return 1;
        }
    };
    let phase2 = fields.get("phase2_budget").copied().unwrap_or("false") == "true";
    let total = total_discriminants();
    if start_idx >= end_idx || end_idx > total {
        set_result(format!(
            "{{\"error\":\"Intervalo invalido [{}, {}) para {} discriminantes.\"}}",
            start_idx, end_idx, total
        ));
        return 1;
    }

    let res = ecpp_search_chunk(&n, start_idx, end_idx, phase2);
    platform::report_progress(end_idx as u32, total as u32);

    let mut out = String::with_capacity(256);
    out.push_str("{\"hits\":[");
    for (i, (k, m, q, disc_idx)) in res.hits.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&format!(
            "{{\"k\":\"{}\",\"k_bits\":{},\"m\":\"{}\",\"q\":\"{}\",\"disc_idx\":{},\"deg\":{}}}",
            k.to_str_dec(),
            k.bit_len(),
            m.to_str_dec(),
            q.to_str_dec(),
            disc_idx,
            disc_entry_deg(*disc_idx)
        ));
    }
    out.push_str("],\"fallbacks_count\":");
    out.push_str(&res.fallbacks.len().to_string());
    out.push('}');
    set_result(out);
    0
}

#[no_mangle]
pub unsafe extern "C" fn wasm_ecpp_build_step(req_ptr: *const u8, req_len: usize) -> i32 {
    let req = match read_utf8(req_ptr, req_len) {
        Ok(s) => s,
        Err(e) => {
            set_result(format!("{{\"found\":false,\"error\":\"{}\"}}", json_escape(&e)));
            return 1;
        }
    };
    let fields = match parse_json_object_fields(req) {
        Ok(v) => v,
        Err(e) => {
            set_result(format!("{{\"found\":false,\"error\":\"{}\"}}", json_escape(&e)));
            return 1;
        }
    };
    let n = match get_str_field(&fields, "n").and_then(|s| BigUint::from_str_dec(&s)) {
        Ok(v) if v >= BigUint::from_u64(3) && !v.is_even() => v,
        _ => {
            set_result("{\"found\":false,\"error\":\"N invalido em wasm_ecpp_build_step.\"}".to_string());
            return 1;
        }
    };
    let cand_items = match get_array_items(&fields, "cands") {
        Ok(v) => v,
        Err(e) => {
            set_result(format!("{{\"found\":false,\"error\":\"{}\"}}", json_escape(&e)));
            return 1;
        }
    };
    let mut cands = Vec::with_capacity(cand_items.len());
    let total_discs = total_discriminants();
    for item in cand_items {
        let cf = match parse_json_object_fields(item) {
            Ok(v) => v,
            Err(e) => {
                set_result(format!("{{\"found\":false,\"error\":\"{}\"}}", json_escape(&e)));
                return 1;
            }
        };
        let m = match get_str_field(&cf, "m").and_then(|s| BigUint::from_str_dec(&s)) {
            Ok(v) => v,
            Err(e) => {
                set_result(format!("{{\"found\":false,\"error\":\"{}\"}}", json_escape(&e)));
                return 1;
            }
        };
        let q = match get_str_field(&cf, "q").and_then(|s| BigUint::from_str_dec(&s)) {
            Ok(v) => v,
            Err(e) => {
                set_result(format!("{{\"found\":false,\"error\":\"{}\"}}", json_escape(&e)));
                return 1;
            }
        };
        let disc_idx: usize = match get_raw_field(&cf, "disc_idx")
            .and_then(|s| s.parse().map_err(|_| "disc_idx invalido".to_string()))
        {
            Ok(v) if v < total_discs => v,
            _ => {
                set_result("{\"found\":false,\"error\":\"disc_idx fora de faixa.\"}".to_string());
                return 1;
            }
        };
        cands.push((m, q, disc_idx));
    }

    match ecpp_build_step_from_candidates(&n, &cands) {
        Some(st) => {
            set_result(format!(
                "{{\"found\":true,\"step\":{{\"n\":\"{}\",\"d\":{},\"m\":\"{}\",\"q\":\"{}\",\"a\":\"{}\",\"b\":\"{}\",\"px\":\"{}\",\"py\":\"{}\"}}}}",
                st.n, st.d, st.m, st.q, st.a, st.b, st.px, st.py
            ));
        }
        None => {
            set_result("{\"found\":false}".to_string());
        }
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn wasm_ecpp_finalize(req_ptr: *const u8, req_len: usize) -> i32 {
    let req = match read_utf8(req_ptr, req_len) {
        Ok(s) => s,
        Err(e) => {
            set_result(format_envelope("error", "utf8", &e, None, "ecpp", None));
            return 1;
        }
    };
    let fields = match parse_json_object_fields(req) {
        Ok(v) => v,
        Err(e) => {
            set_result(format_envelope("error", "parse_json", &e, None, "ecpp", None));
            return 1;
        }
    };
    let n = match get_str_field(&fields, "n").and_then(|s| BigUint::from_str_dec(&s)) {
        Ok(v) if v >= BigUint::from_u64(3) && !v.is_even() => v,
        _ => {
            set_result(format_envelope(
                "error",
                "invalid_n",
                "N invalido em wasm_ecpp_finalize.",
                None,
                "ecpp",
                None,
            ));
            return 1;
        }
    };
    if let Some((base, exp)) = n.is_perfect_power() {
        set_result(format_envelope(
            "composite",
            "potencia_perfeita",
            &format!("N = {}^{}", base, exp),
            Some(base.to_str_dec()),
            "ecpp",
            None,
        ));
        return 0;
    }
    let base_prime = match get_str_field(&fields, "base_prime").and_then(|s| BigUint::from_str_dec(&s)) {
        Ok(v) => v,
        Err(e) => {
            set_result(format_envelope("error", "parse_base", &e, None, "ecpp", None));
            return 1;
        }
    };
    if base_prime.bit_len() > 64 {
        set_result(format_envelope(
            "error",
            "base_too_large",
            &format!("FALHA: base_prime ({} bits) excede 64 bits.", base_prime.bit_len()),
            None,
            "ecpp",
            None,
        ));
        return 1;
    }
    let prove_ms: f64 = get_raw_field(&fields, "prove_ms")
        .ok()
        .and_then(|s| s.parse::<f64>().ok())
        .filter(|v| v.is_finite() && *v >= 0.0)
        .unwrap_or(0.0);

    let step_items = match get_array_items(&fields, "steps") {
        Ok(v) => v,
        Err(e) => {
            set_result(format_envelope("error", "parse_steps", &e, None, "ecpp", None));
            return 1;
        }
    };
    let mut steps = Vec::with_capacity(step_items.len());
    for (idx, item) in step_items.iter().enumerate() {
        let parsed = (|| -> Result<EcppStep, String> {
            let sf = parse_json_object_fields(item)?;
            Ok(EcppStep {
                n: BigUint::from_str_dec(&get_str_field(&sf, "n")?)?,
                d: get_raw_field(&sf, "d")?.parse().map_err(|_| "d invalido")?,
                m: BigUint::from_str_dec(&get_str_field(&sf, "m")?)?,
                q: BigUint::from_str_dec(&get_str_field(&sf, "q")?)?,
                a: BigUint::from_str_dec(&get_str_field(&sf, "a")?)?,
                b: BigUint::from_str_dec(&get_str_field(&sf, "b")?)?,
                px: BigUint::from_str_dec(&get_str_field(&sf, "px")?)?,
                py: BigUint::from_str_dec(&get_str_field(&sf, "py")?)?,
            })
        })();
        match parsed {
            Ok(st) => steps.push(st),
            Err(e) => {
                set_result(format_envelope(
                    "error",
                    "parse_step",
                    &format!("FALHA no passo {}: {}", idx, e),
                    None,
                    "ecpp",
                    None,
                ));
                return 1;
            }
        }
    }

    if steps.is_empty() {
        if n != base_prime {
            set_result(format_envelope(
                "error",
                "broken_chain",
                "FALHA: ECPP vazio com base_prime != N.",
                None,
                "ecpp",
                None,
            ));
            return 1;
        }
    } else {
        if steps[0].n != n {
            set_result(format_envelope(
                "error",
                "broken_chain",
                "FALHA: primeiro passo ECPP nao corresponde a N.",
                None,
                "ecpp",
                None,
            ));
            return 1;
        }
        for i in 0..steps.len() {
            if steps[i].q >= steps[i].n {
                set_result(format_envelope(
                    "error",
                    "broken_chain",
                    &format!("FALHA: passo {} nao reduz o tamanho.", i),
                    None,
                    "ecpp",
                    None,
                ));
                return 1;
            }
            if i + 1 < steps.len() && steps[i].q != steps[i + 1].n {
                set_result(format_envelope(
                    "error",
                    "broken_chain",
                    &format!("FALHA: cadeia quebrada entre passos {} e {}.", i, i + 1),
                    None,
                    "ecpp",
                    None,
                ));
                return 1;
            }
            if let Err(err) = verify_ecpp_step(&steps[i]) {
                set_result(format_envelope(
                    "error",
                    "invalid_step",
                    &format!("FALHA no passo ECPP {}: {}", i, err),
                    None,
                    "ecpp",
                    None,
                ));
                return 1;
            }
        }
        if steps.last().unwrap().q != base_prime {
            set_result(format_envelope(
                "error",
                "broken_chain",
                "FALHA: ultimo q != base_prime.",
                None,
                "ecpp",
                None,
            ));
            return 1;
        }
    }

    match prove_aprcl(&base_prime, 1) {
        AprclResult::Prime { .. } => {
            let cert = EcppCertData {
                n: n.clone(),
                steps,
                base_prime,
                prove_ms,
            };
            let details = format!(
                "Primo certificado via ECPP ({} etapas, base {} bits provada por APR-CL) em {:.2} ms.",
                cert.steps.len(),
                cert.base_prime.bit_len(),
                prove_ms
            );
            set_result(format_envelope(
                "prime",
                "ecpp_cm",
                &details,
                None,
                "ecpp",
                Some(format_ecpp_cert(&cert)),
            ));
            0
        }
        other => {
            set_result(format_envelope(
                "error",
                "invalid_base",
                &format!("FALHA: base_prime nao passou APR-CL: {:?}", other),
                None,
                "ecpp",
                None,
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
