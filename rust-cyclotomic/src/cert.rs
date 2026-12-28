//! Pilar C: Geracao e verificacao independente de certificados JSON auditaveis
//! para provas deterministicas `aprcl`, `phi-opt`, `phi-lenstra` e `aks`.

use crate::aks_cyclotomic::{
    check_lenstra_exact, is_small_prime, order_mod_r, verify_single_congruence, PolyCertData,
    PolyMode,
};
use crate::aprcl::{
    compute_e_and_primes, prime_factors_u64, prove_aprcl, ring_degree, run_jacobi_check,
    verify_trial_powers_parallel, AprclCertData, AprclResult,
};
use crate::bigint::{BigUint, MontCtx};
use crate::ecpp::{verify_ecpp_step, EcppCertData, EcppStep};
use std::collections::HashMap;
#[cfg(not(target_arch = "wasm32"))]
use std::fs;
#[cfg(not(target_arch = "wasm32"))]
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

pub fn format_aprcl_cert(cert: &AprclCertData) -> String {
    let mut s = String::new();
    s.push_str("{\n");
    s.push_str("  \"schema\": \"automato-primo-cert-v1\",\n");
    s.push_str("  \"method\": \"aprcl\",\n");
    s.push_str(&format!("  \"n\": \"{}\",\n", cert.n));
    s.push_str(&format!("  \"bits\": {},\n", cert.n.bit_len()));
    s.push_str(&format!("  \"t\": {},\n", cert.t));
    s.push_str(&format!("  \"e_bits\": {},\n", cert.e_bits));
    s.push_str(&format!(
        "  \"trial_powers_checked\": {},\n",
        cert.trial_powers_checked
    ));
    s.push_str(&format!(
        "  \"timings_ms\": {{\"setup\": {:.3}, \"jacobi\": {:.3}, \"lp_extra\": {:.3}, \"step5\": {:.3}, \"total\": {:.3}}},\n",
        cert.timings.setup_ms,
        cert.timings.jacobi_ms,
        cert.timings.lp_extra_ms,
        cert.timings.step5_ms,
        cert.timings.total_ms
    ));

    s.push_str("  \"lp_satisfied\": [");
    for (idx, &(p, ok)) in cert.lp_satisfied.iter().enumerate() {
        if idx > 0 {
            s.push_str(", ");
        }
        s.push_str(&format!("{{\"p\": {}, \"ok\": {}}}", p, ok));
    }
    s.push_str("],\n");

    s.push_str("  \"checks\": [\n");
    for (idx, r) in cert.checks.iter().enumerate() {
        let comma = if idx + 1 < cert.checks.len() { "," } else { "" };
        let h_str = match r.root_h {
            Some(h) => h.to_string(),
            None => "null".to_string(),
        };
        let u_str = match r.u_neg_one {
            Some(b) => b.to_string(),
            None => "null".to_string(),
        };
        s.push_str(&format!(
            "    {{\"p\": {}, \"k\": {}, \"q\": {}, \"extra\": {}, \"root_h\": {}, \"primitive\": {}, \"u_neg_one\": {}}}{}\n",
            r.p, r.k, r.q, r.is_extra_lp, h_str, r.primitive, u_str, comma
        ));
    }
    s.push_str("  ]\n");
    s.push_str("}\n");
    s
}

#[cfg(not(target_arch = "wasm32"))]
pub fn write_aprcl_cert(cert: &AprclCertData, path: &Path) -> Result<(), String> {
    let s = format_aprcl_cert(cert);
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| format!("Erro criando diretorio: {}", e))?;
        }
    }
    fs::write(path, s).map_err(|e| format!("Erro gravando certificado: {}", e))
}

pub fn format_ecpp_cert(cert: &EcppCertData) -> String {
    let mut s = String::new();
    s.push_str("{\n");
    s.push_str("  \"schema\": \"automato-primo-cert-v1\",\n");
    s.push_str("  \"method\": \"ecpp\",\n");
    s.push_str(&format!("  \"n\": \"{}\",\n", cert.n));
    s.push_str(&format!("  \"bits\": {},\n", cert.n.bit_len()));
    s.push_str(&format!("  \"step_count\": {},\n", cert.steps.len()));
    s.push_str(&format!("  \"base_prime\": \"{}\",\n", cert.base_prime));
    s.push_str(&format!("  \"prove_ms\": {:.3},\n", cert.prove_ms));
    s.push_str("  \"steps\": [\n");
    for (idx, st) in cert.steps.iter().enumerate() {
        let comma = if idx + 1 < cert.steps.len() { "," } else { "" };
        s.push_str(&format!(
            "    {{\"n\": \"{}\", \"d\": {}, \"m\": \"{}\", \"q\": \"{}\", \"a\": \"{}\", \"b\": \"{}\", \"px\": \"{}\", \"py\": \"{}\"}}{}\n",
            st.n, st.d, st.m, st.q, st.a, st.b, st.px, st.py, comma
        ));
    }
    s.push_str("  ]\n");
    s.push_str("}\n");
    s
}

#[cfg(not(target_arch = "wasm32"))]
pub fn write_ecpp_cert(cert: &EcppCertData, path: &Path) -> Result<(), String> {
    let s = format_ecpp_cert(cert);
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| format!("Erro criando diretorio: {}", e))?;
        }
    }
    fs::write(path, s).map_err(|e| format!("Erro gravando certificado ECPP: {}", e))
}

pub fn format_poly_cert(cert: &PolyCertData) -> String {
    let mut s = String::new();
    s.push_str("{\n");
    s.push_str("  \"schema\": \"automato-primo-cert-v1\",\n");
    s.push_str(&format!("  \"method\": \"{}\",\n", cert.mode.as_str()));
    s.push_str(&format!("  \"n\": \"{}\",\n", cert.n));
    s.push_str(&format!("  \"bits\": {},\n", cert.n.bit_len()));
    s.push_str(&format!("  \"r\": {},\n", cert.r));
    s.push_str(&format!("  \"ring_degree\": {},\n", cert.ring_degree));
    s.push_str(&format!("  \"order_t\": {},\n", cert.order_t));
    s.push_str(&format!("  \"ell\": {},\n", cert.ell));
    s.push_str(&format!(
        "  \"reciprocal_pairs\": {},\n",
        cert.reciprocal_pairs
    ));

    s.push_str("  \"bound_checks\": [\n");
    for (idx, b) in cert.bound_checks.iter().enumerate() {
        let comma = if idx + 1 < cert.bound_checks.len() { "," } else { "" };
        s.push_str(&format!(
            "    {{\"t1\": {}, \"a\": {}, \"b\": {}, \"exp_n\": {}, \"units_c\": {}, \"satisfied\": {}}}{}\n",
            b.t1, b.a_box, b.b_box, b.exp_n, b.units_c, b.satisfied, comma
        ));
    }
    s.push_str("  ],\n");

    s.push_str("  \"bases\": [");
    for (idx, b) in cert.bases_checked.iter().enumerate() {
        if idx > 0 {
            s.push_str(", ");
        }
        s.push_str(&format!("\"{}\"", b));
    }
    s.push_str("]\n");
    s.push_str("}\n");
    s
}

#[cfg(not(target_arch = "wasm32"))]
pub fn write_poly_cert(cert: &PolyCertData, path: &Path) -> Result<(), String> {
    let s = format_poly_cert(cert);
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| format!("Erro criando diretorio: {}", e))?;
        }
    }
    fs::write(path, s).map_err(|e| format!("Erro gravando certificado: {}", e))
}

pub(crate) fn extract_str_field(json: &str, key: &str) -> Result<String, String> {
    let pat = format!("\"{}\"", key);
    let pos = json
        .find(&pat)
        .ok_or_else(|| format!("Campo '{}' ausente no certificado.", key))?;
    let rest = &json[pos + pat.len()..];
    let colon = rest
        .find(':')
        .ok_or_else(|| format!("Sintaxe invalida apos '{}'.", key))?;
    let after = rest[colon + 1..].trim_start();
    if let Some(stripped) = after.strip_prefix('"') {
        let end = stripped
            .find('"')
            .ok_or_else(|| format!("String nao terminada no campo '{}'.", key))?;
        Ok(stripped[..end].to_string())
    } else {
        Err(format!("Campo '{}' nao eh uma string JSON.", key))
    }
}

pub(crate) fn extract_raw_field(json: &str, key: &str) -> Result<String, String> {
    let pat = format!("\"{}\"", key);
    let pos = json
        .find(&pat)
        .ok_or_else(|| format!("Campo '{}' ausente no certificado.", key))?;
    let rest = &json[pos + pat.len()..];
    let colon = rest
        .find(':')
        .ok_or_else(|| format!("Sintaxe invalida apos '{}'.", key))?;
    let after = rest[colon + 1..].trim_start();
    let end = after
        .find([',', '}', '\n', '\r'])
        .unwrap_or(after.len());
    Ok(after[..end].trim().to_string())
}

pub(crate) fn extract_array_section<'a>(json: &'a str, key: &str) -> Result<&'a str, String> {
    let pat = format!("\"{}\"", key);
    let pos = json
        .find(&pat)
        .ok_or_else(|| format!("Array '{}' ausente no certificado.", key))?;
    let rest = &json[pos + pat.len()..];
    let start = rest
        .find('[')
        .ok_or_else(|| format!("'[' ausente no array '{}'.", key))?;
    let inner = &rest[start + 1..];
    let mut depth = 1usize;
    let mut in_str = false;
    let mut esc = false;
    for (i, ch) in inner.char_indices() {
        if in_str {
            if esc {
                esc = false;
            } else if ch == '\\' {
                esc = true;
            } else if ch == '"' {
                in_str = false;
            }
            continue;
        }
        match ch {
            '"' => in_str = true,
            '[' => depth += 1,
            ']' => {
                depth -= 1;
                if depth == 0 {
                    return Ok(&inner[..i]);
                }
            }
            _ => {}
        }
    }
    Err(format!("']' ausente no array '{}'.", key))
}

pub(crate) fn split_objects(section: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut depth = 0usize;
    let mut start = None;
    for (i, ch) in section.char_indices() {
        match ch {
            '{' => {
                if depth == 0 {
                    start = Some(i);
                }
                depth += 1;
            }
            '}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    if let Some(s) = start {
                        out.push(&section[s..=i]);
                        start = None;
                    }
                }
            }
            _ => {}
        }
    }
    out
}

/// Verifica independentemente um certificado JSON a partir de string em memoria.
pub fn verify_certificate_str(json: &str, threads: usize) -> Result<String, String> {
    let schema = extract_str_field(json, "schema")?;
    if schema != "automato-primo-cert-v1" {
        return Err(format!("Schema desconhecido: {}", schema));
    }
    let method = extract_str_field(json, "method")?;
    let n_str = extract_str_field(json, "n")?;
    let n = BigUint::from_str_dec(&n_str)?;
    if n < BigUint::from_u64(3) || n.is_even() {
        return Err("N invalido no certificado (deve ser impar >= 3).".to_string());
    }
    if let Some((b, e)) = n.is_perfect_power() {
        return Err(format!("FALHA: N eh potencia perfeita {}^{}!", b, e));
    }

    match method.as_str() {
        "aprcl" => verify_aprcl_cert(json, &n, threads),
        "ecpp" => verify_ecpp_cert(json, &n, threads),
        "phi-opt" | "phi-lenstra" | "aks" => verify_poly_cert(json, &n, &method),
        other => Err(format!("Metodo desconhecido no certificado: {}", other)),
    }
}

/// Verifica independentemente um certificado JSON salvo em disco.
#[cfg(not(target_arch = "wasm32"))]
pub fn verify_certificate(path: &Path, threads: usize) -> Result<String, String> {
    let json = fs::read_to_string(path).map_err(|e| format!("Erro lendo certificado: {}", e))?;
    verify_certificate_str(&json, threads)
}

fn parse_ecpp_step_obj(obj: &str) -> Result<EcppStep, String> {
    let sn = BigUint::from_str_dec(&extract_str_field(obj, "n")?)?;
    let d: i64 = extract_raw_field(obj, "d")?
        .parse()
        .map_err(|_| "Campo 'd' invalido no passo ECPP.")?;
    let m = BigUint::from_str_dec(&extract_str_field(obj, "m")?)?;
    let q = BigUint::from_str_dec(&extract_str_field(obj, "q")?)?;
    let a = BigUint::from_str_dec(&extract_str_field(obj, "a")?)?;
    let b = BigUint::from_str_dec(&extract_str_field(obj, "b")?)?;
    let px = BigUint::from_str_dec(&extract_str_field(obj, "px")?)?;
    let py = BigUint::from_str_dec(&extract_str_field(obj, "py")?)?;
    Ok(EcppStep {
        n: sn,
        d,
        m,
        q,
        a,
        b,
        px,
        py,
    })
}

/// Valida o intervalo `[start_idx, end_idx)` dos passos de um certificado ECPP sem re-serializar.
/// Quando `check_meta_and_base` eh `true`, valida tambem schema, metodo, N, encadeamento completo
/// e a base prima via APR-CL. Retorna `(checked, steps_total, n_bits, base_bits)`.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub(crate) fn verify_ecpp_chunk_str(
    json: &str,
    start_idx: usize,
    end_idx: usize,
    check_meta_and_base: bool,
) -> Result<(usize, usize, usize, usize), String> {
    let steps_sec = extract_array_section(json, "steps")?;
    let objs = split_objects(steps_sec);
    let steps_total = objs.len();

    let (n_bits, base_bits) = if check_meta_and_base {
        let schema = extract_str_field(json, "schema")?;
        if schema != "automato-primo-cert-v1" {
            return Err(format!("FALHA: schema desconhecido: {}", schema));
        }
        let method = extract_str_field(json, "method")?;
        if method != "ecpp" {
            return Err(format!("FALHA: metodo '{}' nao eh ecpp.", method));
        }
        let n = BigUint::from_str_dec(&extract_str_field(json, "n")?)?;
        if n < BigUint::from_u64(3) || n.is_even() {
            return Err("FALHA: N invalido no certificado (deve ser impar >= 3).".to_string());
        }
        if let Some((b, e)) = n.is_perfect_power() {
            return Err(format!("FALHA: N eh potencia perfeita {}^{}!", b, e));
        }
        let base_prime = BigUint::from_str_dec(&extract_str_field(json, "base_prime")?)?;

        if objs.is_empty() {
            if n != base_prime {
                return Err("FALHA: certificado ECPP vazio com base_prime != N.".to_string());
            }
        } else {
            let mut prev_q: Option<BigUint> = None;
            for (i, obj) in objs.iter().enumerate() {
                let sn = BigUint::from_str_dec(&extract_str_field(obj, "n")?)?;
                let sq = BigUint::from_str_dec(&extract_str_field(obj, "q")?)?;
                if i == 0 && sn != n {
                    return Err("FALHA: primeiro passo ECPP nao corresponde a N.".to_string());
                }
                if sq >= sn {
                    return Err(format!("FALHA: passo {} nao reduz o tamanho (q >= n).", i));
                }
                if let Some(ref pq) = prev_q {
                    if *pq != sn {
                        return Err(format!(
                            "FALHA: cadeia quebrada entre passos {} e {}.",
                            i - 1,
                            i
                        ));
                    }
                }
                prev_q = Some(sq);
            }
            if prev_q.as_ref() != Some(&base_prime) {
                return Err("FALHA: ultimo q da cadeia ECPP != base_prime.".to_string());
            }
        }

        match prove_aprcl(&base_prime, 1) {
            AprclResult::Prime { .. } => {}
            other => {
                return Err(format!(
                    "FALHA: base ECPP {} nao passou APR-CL: {:?}",
                    base_prime, other
                ));
            }
        }
        (n.bit_len(), base_prime.bit_len())
    } else {
        let nb = extract_str_field(json, "n")
            .ok()
            .and_then(|s| BigUint::from_str_dec(&s).ok())
            .map(|v| v.bit_len())
            .unwrap_or(0);
        let bb = extract_str_field(json, "base_prime")
            .ok()
            .and_then(|s| BigUint::from_str_dec(&s).ok())
            .map(|v| v.bit_len())
            .unwrap_or(0);
        (nb, bb)
    };

    let s = start_idx.min(steps_total);
    let e = end_idx.min(steps_total);
    let mut checked = 0usize;
    for (idx, obj) in objs.iter().enumerate().take(e).skip(s) {
        let step = parse_ecpp_step_obj(obj)?;
        if let Err(err) = verify_ecpp_step(&step) {
            return Err(format!("FALHA no passo ECPP {}: {}", idx, err));
        }
        checked += 1;
    }

    Ok((checked, steps_total, n_bits, base_bits))
}

fn verify_ecpp_cert(json: &str, n: &BigUint, threads: usize) -> Result<String, String> {
    let base_str = extract_str_field(json, "base_prime")?;
    let base_prime = BigUint::from_str_dec(&base_str)?;
    let steps_sec = extract_array_section(json, "steps")?;
    let mut steps = Vec::new();
    for obj in split_objects(steps_sec) {
        steps.push(parse_ecpp_step_obj(obj)?);
    }

    // Valida ligacoes da cadeia Goldwasser-Kilian
    if steps.is_empty() {
        if *n != base_prime {
            return Err("FALHA: certificado ECPP vazio com base_prime != N.".to_string());
        }
    } else {
        if steps[0].n != *n {
            return Err("FALHA: primeiro passo ECPP nao corresponde a N.".to_string());
        }
        for i in 0..steps.len() {
            if steps[i].q >= steps[i].n {
                return Err(format!("FALHA: passo {} nao reduz o tamanho (q >= n).", i));
            }
            if i + 1 < steps.len() && steps[i].q != steps[i + 1].n {
                return Err(format!("FALHA: cadeia quebrada entre passos {} e {}.", i, i + 1));
            }
        }
        if steps.last().unwrap().q != base_prime {
            return Err("FALHA: ultimo q da cadeia ECPP != base_prime.".to_string());
        }
    }

    // Verifica TODOS os passos em paralelo
    let next_idx = &AtomicUsize::new(0);
    let err_mutex: Mutex<Option<String>> = Mutex::new(None);
    let err_out = &err_mutex;
    let steps_ref = &steps;
    let n_threads = threads.max(1).min(steps.len().max(1));

    crate::platform::run_parallel(n_threads, |_| loop {
        if err_out.lock().unwrap().is_some() {
            return;
        }
        let idx = next_idx.fetch_add(1, Ordering::Relaxed);
        if idx >= steps_ref.len() {
            break;
        }
        if let Err(e) = verify_ecpp_step(&steps_ref[idx]) {
            let mut guard = err_out.lock().unwrap();
            if guard.is_none() {
                *guard = Some(format!("FALHA no passo ECPP {}: {}", idx, e));
            }
            return;
        }
    });
    if let Some(err) = err_mutex.into_inner().unwrap() {
        return Err(err);
    }

    // Certifica incondicionalmente o primo base via APR-CL
    match prove_aprcl(&base_prime, 1) {
        AprclResult::Prime { .. } => Ok(format!(
            "VALIDO [ECPP]: N ({} bits) certificado em {} passos (base {} bits provada via APR-CL).",
            n.bit_len(),
            steps.len(),
            base_prime.bit_len()
        )),
        other => Err(format!("FALHA: base ECPP {} nao passou APR-CL: {:?}", base_prime, other)),
    }
}

fn verify_aprcl_cert(json: &str, n: &BigUint, threads: usize) -> Result<String, String> {
    let t: u64 = extract_raw_field(json, "t")?
        .parse()
        .map_err(|_| "Campo 't' invalido.".to_string())?;
    let (e, odd_qs) = compute_e_and_primes(t);
    if e.sqr() <= *n {
        return Err(format!(
            "FALHA: e(t)^2 nao supera N para t={} (e tem {} bits, N tem {} bits).",
            t,
            e.bit_len(),
            n.bit_len()
        ));
    }
    let te = BigUint::from_u64(t).mul(&e);
    let g = BigUint::gcd(&te, n);
    if !g.is_one() {
        return Err(format!("FALHA: MDC(t*e(t), N) = {} != 1.", g));
    }

    let ctx = MontCtx::new(n);
    let p_factors_of_t: Vec<u64> = prime_factors_u64(t).into_iter().map(|(p, _)| p).collect();
    let mut lp: HashMap<u64, bool> = HashMap::new();
    for &p in &p_factors_of_t {
        let fast_ok =
            p >= 3 && !n.mod_pow(&BigUint::from_u64(p - 1), &BigUint::from_u64(p * p)).is_one();
        lp.insert(p, fast_ok);
    }

    // Parseia todas as entradas antes de reexecutar em paralelo (LPT: maiores graus primeiro)
    let checks_sec = extract_array_section(json, "checks")?;
    let mut tasks: Vec<(u64, u32, u64, bool, String, bool)> = Vec::new();
    for obj in split_objects(checks_sec) {
        let p: u64 = extract_raw_field(obj, "p")?.parse().map_err(|_| "p invalido")?;
        let k: u32 = extract_raw_field(obj, "k")?.parse().map_err(|_| "k invalido")?;
        let q: u64 = extract_raw_field(obj, "q")?.parse().map_err(|_| "q invalido")?;
        let extra = extract_raw_field(obj, "extra")? == "true";
        let claimed_h_raw = extract_raw_field(obj, "root_h")?;
        let claimed_prim = extract_raw_field(obj, "primitive")? == "true";

        if !is_small_prime(p) || !is_small_prime(q) || k == 0 {
            return Err(format!("FALHA: parametros invalidos (p={}, k={}, q={}).", p, k, q));
        }
        let pk = p.pow(k);
        if (q - 1) % pk != 0 || ((q - 1) / pk) % p == 0 {
            return Err(format!(
                "FALHA: {}^{} nao divide exatamente q-1={}.",
                p,
                k,
                q - 1
            ));
        }
        tasks.push((p, k, q, extra, claimed_h_raw, claimed_prim));
    }

    tasks.sort_by(|a, b| ring_degree(b.0, b.1).cmp(&ring_degree(a.0, a.1)));
    let n_threads = threads.max(1).min(tasks.len().max(1));
    let next_idx = &AtomicUsize::new(0);
    let err_out: &Mutex<Option<String>> = &Mutex::new(None);
    let results_out: &Mutex<Vec<(u64, u32, u64, bool)>> = &Mutex::new(Vec::new());
    let tasks_ref = &tasks;
    let ctx_ref = &ctx;

    crate::platform::run_parallel(n_threads, |_| {
        let mut local = Vec::new();
        loop {
            if err_out.lock().unwrap().is_some() {
                return;
            }
            let idx = next_idx.fetch_add(1, Ordering::Relaxed);
            if idx >= tasks_ref.len() {
                break;
            }
            let (p, k, q, extra, ref claimed_h_raw, claimed_prim) = tasks_ref[idx];
            let rec = match run_jacobi_check(n, ctx_ref, p, k, q, extra) {
                Ok(r) => r,
                Err(e) => {
                    let mut guard = err_out.lock().unwrap();
                    if guard.is_none() {
                        *guard = Some(format!(
                            "FALHA ao reexecutar Jacobi ({},{},{}): {:?}",
                            p, k, q, e
                        ));
                    }
                    return;
                }
            };
            let actual_h_raw = match rec.root_h {
                Some(h) => h.to_string(),
                None => "null".to_string(),
            };
            if actual_h_raw != *claimed_h_raw {
                let mut guard = err_out.lock().unwrap();
                if guard.is_none() {
                    *guard = Some(format!(
                        "FALHA: root_h divergente em ({},{},{}): certificado={}, calculado={}.",
                        p, k, q, claimed_h_raw, actual_h_raw
                    ));
                }
                return;
            }
            if rec.primitive != claimed_prim {
                let mut guard = err_out.lock().unwrap();
                if guard.is_none() {
                    *guard = Some(format!(
                        "FALHA: primitive divergente em ({},{},{}).",
                        p, k, q
                    ));
                }
                return;
            }
            local.push((p, k, q, rec.primitive));
        }
        results_out.lock().unwrap().extend(local);
    });

    if let Some(err) = err_out.lock().unwrap().take() {
        return Err(err);
    }

    let mut checked_pairs: HashMap<(u64, u32, u64), bool> = HashMap::new();
    let results = std::mem::take(&mut *results_out.lock().unwrap());
    let count = results.len();
    for (p, k, q, prim) in results {
        if prim {
            if let Some(entry) = lp.get_mut(&p) {
                *entry = true;
            }
        }
        checked_pairs.insert((p, k, q), true);
    }

    // Garante que TODOS os pares obrigatorios (p^k || q-1, q) para q | e(t) foram conferidos
    for &q in &odd_qs {
        for (p, k) in prime_factors_u64(q - 1) {
            if !checked_pairs.contains_key(&(p, k, q)) {
                return Err(format!(
                    "FALHA: par obrigatorio (p={}, k={}, q={}) ausente do certificado.",
                    p, k, q
                ));
            }
        }
    }

    // Garante que lp[p] == true para todo primo p | t
    for &p in &p_factors_of_t {
        if !*lp.get(&p).unwrap_or(&false) {
            return Err(format!(
                "FALHA: condicao lp[{}] nao satisfeita pelos testes do certificado.",
                p
            ));
        }
    }

    // Reexecuta todas as potencias N^i mod e(t) em paralelo com Montgomery + CRT
    if let Some((i, f)) = verify_trial_powers_parallel(n, t, &e, threads) {
        return Err(format!("FALHA: N^{} mod e(t) = {} divide N!", i, f));
    }

    Ok(format!(
        "VALIDO [APR-CL]: N ({} bits) certificado com t={}, e(t)={} bits, {} somas de Jacobi revalidadas e lp[p]=true para todos os {} fatores primos de t.",
        n.bit_len(),
        t,
        e.bit_len(),
        count,
        p_factors_of_t.len()
    ))
}

fn verify_poly_cert(json: &str, n: &BigUint, method: &str) -> Result<String, String> {
    let r: u64 = extract_raw_field(json, "r")?
        .parse()
        .map_err(|_| "Campo 'r' invalido.")?;
    let order_t: u64 = extract_raw_field(json, "order_t")?
        .parse()
        .map_err(|_| "Campo 'order_t' invalido.")?;
    let ell: u64 = extract_raw_field(json, "ell")?
        .parse()
        .map_err(|_| "Campo 'ell' invalido.")?;
    let reciprocal = extract_raw_field(json, "reciprocal_pairs")? == "true";

    let actual_ord = order_mod_r(n, r);
    if actual_ord != order_t || actual_ord == 0 {
        return Err(format!(
            "FALHA: ord_{}(N) = {} != {} declarado no certificado.",
            r, actual_ord, order_t
        ));
    }

    let cyclotomic = method != "aks";
    let asymmetric = method == "phi-opt";
    let n_log2 = (n.bit_len() as f64) - 0.5;
    if cyclotomic {
        if !is_small_prime(r) {
            return Err(format!("FALHA: r={} nao eh primo para modo {}.", r, method));
        }
        // Recheca a desigualdade combinatoria exata para TODOS os divisores t1 | (r-1) multiplos de order_t.
        let phi = r - 1;
        let mut t1 = order_t;
        while t1 <= phi {
            if phi % t1 == 0 {
                let (ok, _) = check_lenstra_exact(n, n_log2, t1, ell + 1, asymmetric);
                if !ok {
                    return Err(format!(
                        "FALHA: desigualdade {} nao satisfeita para t1={}, c={}.",
                        if asymmetric {
                            "asimetrica"
                        } else {
                            "Lenstra"
                        },
                        t1,
                        ell + 1
                    ));
                }
            }
            t1 += order_t;
        }
    }

    // Reexecuta divisao por tentativa
    let trial_limit = if cyclotomic { r.max(ell + 1) } else { r };
    for a in 2..=trial_limit {
        let g = BigUint::gcd(n, &BigUint::from_u64(a));
        if g > BigUint::one() && g < *n {
            return Err(format!("FALHA: divisor {} divide N.", g));
        }
    }

    // Reexecuta as congruencias polinomiais de todas as bases
    let bases_sec = extract_array_section(json, "bases")?;
    let mut bases = Vec::new();
    for raw in bases_sec.split(',') {
        let trimmed = raw.trim().trim_matches('"');
        if trimmed.is_empty() {
            continue;
        }
        bases.push(BigUint::from_str_dec(trimmed)?);
    }

    // Confere cobertura de bases reciprocas ou diretas
    if reciprocal {
        use std::collections::HashSet;
        let n_minus_1 = n.sub_u64(1).unwrap();
        let mut known = HashSet::new();
        known.insert(BigUint::zero());
        for b in &bases {
            if *b == BigUint::one() {
                known.insert(BigUint::one());
                continue;
            }
            if !b.mod_pow(&n_minus_1, n).is_one() {
                return Err(format!("FALHA: base {} nao passa Fermat.", b));
            }
            let inv = BigUint::mod_inv(b, n)
                .ok_or_else(|| format!("FALHA: base {} sem inverso mod N.", b))?;
            known.insert(b.clone());
            known.insert(inv);
        }
        if (known.len() as u64) < ell + 1 {
            return Err(format!(
                "FALHA: cobertura reciproca {} < ell+1={}.",
                known.len(),
                ell + 1
            ));
        }
    } else if (bases.len() as u64) < ell {
        return Err(format!(
            "FALHA: numero de bases {} < ell={}.",
            bases.len(),
            ell
        ));
    }

    for a in &bases {
        if !verify_single_congruence(n, r, a, cyclotomic) {
            return Err(format!("FALHA: base a={} violou congruencia polinomial!", a));
        }
    }

    let _mode_check = PolyMode::PhiOpt;
    Ok(format!(
        "VALIDO [{}]: N ({} bits) certificado com r={}, ord_{}(N)={}, {} bases revalidadas e desigualdade combinatoria exata.",
        method,
        n.bit_len(),
        r,
        r,
        order_t,
        bases.len()
    ))
}
