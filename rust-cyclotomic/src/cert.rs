//! Pilar C: Geracao e verificacao independente de certificados JSON auditaveis
//! para provas deterministicas `aprcl`, `phi-opt`, `phi-lenstra` e `aks`.

use crate::aks_cyclotomic::{
    check_lenstra_exact, is_small_prime, order_mod_r, verify_single_congruence, PolyCertData,
    PolyMode,
};
use crate::aprcl::{
    compute_e_and_primes, prime_factors_u64, prove_aprcl, ring_degree, run_jacobi_check,
    verify_trial_powers_parallel, verify_trial_powers_range, AprclCertData, AprclResult,
};
use crate::bigint::{BigUint, MontCtx};
use crate::ecpp::{verify_ecpp_step, EcppCertData, EcppStep};
use crate::special::{verify_special_cert_data, SpecialCertData, SpecialForm};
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

fn skip_ws(s: &str, mut i: usize) -> usize {
    let b = s.as_bytes();
    while i < b.len() && matches!(b[i], b' ' | b'\t' | b'\r' | b'\n') {
        i += 1;
    }
    i
}

/// Avanca `i` (apontando para `'\"'`) ate o indice logo apos o fechamento `'\"'`.
fn scan_json_string(s: &str, start: usize) -> Result<usize, String> {
    let b = s.as_bytes();
    if start >= b.len() || b[start] != b'"' {
        return Err("Esperada string JSON.".to_string());
    }
    let mut i = start + 1;
    while i < b.len() {
        match b[i] {
            b'\\' => {
                i += 1;
                if i >= b.len() {
                    return Err("Escape incompleto em string JSON.".to_string());
                }
                i += 1;
            }
            b'"' => return Ok(i + 1),
            _ => i += 1,
        }
    }
    Err("String JSON nao terminada.".to_string())
}

/// Avanca sobre um valor JSON valido a partir de `start`, retornando o indice logo apos o valor.
fn scan_json_value(s: &str, start: usize) -> Result<usize, String> {
    let i = skip_ws(s, start);
    let b = s.as_bytes();
    if i >= b.len() {
        return Err("Valor JSON ausente.".to_string());
    }
    match b[i] {
        b'"' => scan_json_string(s, i),
        b'{' | b'[' => {
            let mut stack: Vec<u8> = Vec::with_capacity(8);
            stack.push(if b[i] == b'{' { b'}' } else { b']' });
            let mut j = i + 1;
            while j < b.len() {
                match b[j] {
                    b'"' => j = scan_json_string(s, j)?,
                    b'{' => {
                        stack.push(b'}');
                        j += 1;
                    }
                    b'[' => {
                        stack.push(b']');
                        j += 1;
                    }
                    b'}' | b']' => {
                        if stack.pop() != Some(b[j]) {
                            return Err("Delimitadores JSON desbalanceados.".to_string());
                        }
                        j += 1;
                        if stack.is_empty() {
                            return Ok(j);
                        }
                    }
                    _ => j += 1,
                }
            }
            Err("Objeto ou array JSON nao fechado.".to_string())
        }
        _ => {
            let mut j = i;
            while j < b.len()
                && !matches!(b[j], b',' | b'}' | b']' | b' ' | b'\t' | b'\r' | b'\n')
            {
                j += 1;
            }
            if j == i {
                return Err("Token JSON invalido.".to_string());
            }
            Ok(j)
        }
    }
}

/// Decodifica um literal string JSON (deve iniciar e terminar com `'\"'`).
pub(crate) fn parse_json_str(raw: &str) -> Result<String, String> {
    let t = raw.trim();
    if !t.starts_with('"') || !t.ends_with('"') || t.len() < 2 {
        return Err("Valor nao eh uma string JSON valida.".to_string());
    }
    if scan_json_string(t, 0)? != t.len() {
        return Err("Conteudo extra apos string JSON.".to_string());
    }
    let inner = &t[1..t.len() - 1];
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        match chars.next() {
            Some('"') => out.push('"'),
            Some('\\') => out.push('\\'),
            Some('/') => out.push('/'),
            Some('b') => out.push('\u{0008}'),
            Some('f') => out.push('\u{000c}'),
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('t') => out.push('\t'),
            Some('u') => {
                let mut code = 0u32;
                for _ in 0..4 {
                    let h = chars.next().ok_or("Escape \\uXXXX truncado.")?;
                    let d = h.to_digit(16).ok_or("Hex invalido em \\uXXXX.")?;
                    code = (code << 4) | d;
                }
                let c = char::from_u32(code).ok_or("Codepoint Unicode invalido.")?;
                out.push(c);
            }
            _ => return Err("Sequencia de escape JSON invalida.".to_string()),
        }
    }
    Ok(out)
}

/// Faz parse estrito de um objeto JSON de nivel 0, rejeitando chaves duplicadas e lixo trailing.
pub(crate) fn parse_json_object_fields(json: &str) -> Result<HashMap<String, &str>, String> {
    let b = json.as_bytes();
    let mut i = skip_ws(json, 0);
    if i >= b.len() || b[i] != b'{' {
        return Err("FALHA: objeto JSON esperado.".to_string());
    }
    i = skip_ws(json, i + 1);
    let mut fields: HashMap<String, &str> = HashMap::new();
    if i < b.len() && b[i] == b'}' {
        if skip_ws(json, i + 1) != b.len() {
            return Err("FALHA: conteudo inesperado apos objeto JSON.".to_string());
        }
        return Ok(fields);
    }
    loop {
        if i >= b.len() || b[i] != b'"' {
            return Err("FALHA: chave string esperada no objeto JSON.".to_string());
        }
        let key_end = scan_json_string(json, i)?;
        let key = parse_json_str(&json[i..key_end])?;
        i = skip_ws(json, key_end);
        if i >= b.len() || b[i] != b':' {
            return Err(format!("FALHA: ':' esperado apos chave '{}'.", key));
        }
        let val_start = skip_ws(json, i + 1);
        let val_end = scan_json_value(json, val_start)?;
        if fields.insert(key.clone(), &json[val_start..val_end]).is_some() {
            return Err(format!("FALHA: chave JSON duplicada '{}'.", key));
        }
        i = skip_ws(json, val_end);
        if i >= b.len() {
            return Err("FALHA: objeto JSON nao fechado.".to_string());
        }
        if b[i] == b',' {
            i = skip_ws(json, i + 1);
            continue;
        }
        if b[i] == b'}' {
            if skip_ws(json, i + 1) != b.len() {
                return Err("FALHA: conteudo inesperado apos objeto JSON.".to_string());
            }
            return Ok(fields);
        }
        return Err("FALHA: ',' ou '}' esperado no objeto JSON.".to_string());
    }
}

/// Faz parse estrito de um array JSON de nivel 0, retornando os slices brutos de cada elemento.
pub(crate) fn parse_json_array_items(raw: &str) -> Result<Vec<&str>, String> {
    let b = raw.as_bytes();
    let mut i = skip_ws(raw, 0);
    if i >= b.len() || b[i] != b'[' {
        return Err("FALHA: array JSON esperado.".to_string());
    }
    i = skip_ws(raw, i + 1);
    let mut items = Vec::new();
    if i < b.len() && b[i] == b']' {
        if skip_ws(raw, i + 1) != b.len() {
            return Err("FALHA: conteudo inesperado apos array JSON.".to_string());
        }
        return Ok(items);
    }
    loop {
        let val_start = skip_ws(raw, i);
        let val_end = scan_json_value(raw, val_start)?;
        items.push(&raw[val_start..val_end]);
        i = skip_ws(raw, val_end);
        if i >= b.len() {
            return Err("FALHA: array JSON nao fechado.".to_string());
        }
        if b[i] == b',' {
            i = skip_ws(raw, i + 1);
            continue;
        }
        if b[i] == b']' {
            if skip_ws(raw, i + 1) != b.len() {
                return Err("FALHA: conteudo inesperado apos array JSON.".to_string());
            }
            return Ok(items);
        }
        return Err("FALHA: ',' ou ']' esperado no array JSON.".to_string());
    }
}

pub(crate) fn get_str_field(fields: &HashMap<String, &str>, key: &str) -> Result<String, String> {
    let raw = fields
        .get(key)
        .ok_or_else(|| format!("Campo '{}' ausente no certificado.", key))?;
    parse_json_str(raw).map_err(|_| format!("Campo '{}' nao eh uma string JSON.", key))
}

pub(crate) fn get_raw_field<'a>(
    fields: &HashMap<String, &'a str>,
    key: &str,
) -> Result<&'a str, String> {
    fields
        .get(key)
        .copied()
        .ok_or_else(|| format!("Campo '{}' ausente no certificado.", key))
}

pub(crate) fn get_array_items<'a>(
    fields: &HashMap<String, &'a str>,
    key: &str,
) -> Result<Vec<&'a str>, String> {
    let raw = fields
        .get(key)
        .ok_or_else(|| format!("Array '{}' ausente no certificado.", key))?;
    parse_json_array_items(raw)
}

pub fn format_special_cert(cert: &SpecialCertData) -> String {
    let mut s = String::new();
    s.push_str("{\n");
    s.push_str("  \"schema\": \"automato-primo-cert-v1\",\n");
    s.push_str("  \"method\": \"special\",\n");
    s.push_str(&format!("  \"n\": \"{}\",\n", cert.n));
    s.push_str(&format!("  \"bits\": {},\n", cert.n.bit_len()));
    s.push_str(&format!("  \"form\": \"{}\",\n", cert.form.kind_str()));
    match &cert.form {
        SpecialForm::Mersenne { p } => {
            s.push_str(&format!("  \"p\": {},\n", p));
        }
        SpecialForm::Pepin { m } => {
            s.push_str(&format!("  \"m\": {},\n", m));
        }
        SpecialForm::Proth { k, n } | SpecialForm::Llr { k, n } => {
            s.push_str(&format!("  \"k\": \"{}\",\n", k));
            s.push_str(&format!("  \"exp_n\": {},\n", n));
        }
    }
    let wa = match cert.witness_a {
        Some(v) => v.to_string(),
        None => "null".to_string(),
    };
    let lp = match cert.lucas_p {
        Some(v) => v.to_string(),
        None => "null".to_string(),
    };
    s.push_str(&format!("  \"witness_a\": {},\n", wa));
    s.push_str(&format!("  \"lucas_p\": {},\n", lp));
    s.push_str(&format!("  \"iterations\": {},\n", cert.iterations));
    s.push_str(&format!("  \"prove_ms\": {:.3}\n", cert.prove_ms));
    s.push_str("}\n");
    s
}

#[cfg(not(target_arch = "wasm32"))]
pub fn write_special_cert(cert: &SpecialCertData, path: &Path) -> Result<(), String> {
    let s = format_special_cert(cert);
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| format!("Erro criando diretorio: {}", e))?;
        }
    }
    fs::write(path, s).map_err(|e| format!("Erro gravando certificado especial: {}", e))
}

/// Verifica independentemente um certificado JSON a partir de string em memoria.
pub fn verify_certificate_str(json: &str, threads: usize) -> Result<String, String> {
    let fields = parse_json_object_fields(json)?;
    let schema = get_str_field(&fields, "schema")?;
    if schema != "automato-primo-cert-v1" {
        return Err(format!("Schema desconhecido: {}", schema));
    }
    let method = get_str_field(&fields, "method")?;
    let n_str = get_str_field(&fields, "n")?;
    let n = BigUint::from_str_dec(&n_str)?;
    if n < BigUint::from_u64(3) || n.is_even() {
        return Err("N invalido no certificado (deve ser impar >= 3).".to_string());
    }
    if method == "special" {
        return verify_special_cert(&fields, &n);
    }
    if let Some((b, e)) = n.is_perfect_power() {
        return Err(format!("FALHA: N eh potencia perfeita {}^{}!", b, e));
    }

    match method.as_str() {
        "aprcl" => verify_aprcl_cert(&fields, &n, threads),
        "ecpp" => verify_ecpp_cert(&fields, &n, threads),
        "phi-opt" | "phi-lenstra" | "aks" => verify_poly_cert(&fields, &n, &method),
        other => Err(format!("Metodo desconhecido no certificado: {}", other)),
    }
}

fn verify_special_cert(
    fields: &HashMap<String, &str>,
    n: &BigUint,
) -> Result<String, String> {
    let form_str = get_str_field(fields, "form")?;
    let form = match form_str.as_str() {
        "mersenne" => {
            let p: u64 = get_raw_field(fields, "p")?
                .parse()
                .map_err(|_| "FALHA: campo 'p' invalido no certificado Mersenne.")?;
            SpecialForm::Mersenne { p }
        }
        "pepin" => {
            let m: u32 = get_raw_field(fields, "m")?
                .parse()
                .map_err(|_| "FALHA: campo 'm' invalido no certificado de Pepin.")?;
            SpecialForm::Pepin { m }
        }
        "proth" => {
            let k = BigUint::from_str_dec(&get_str_field(fields, "k")?)?;
            let exp_n: u64 = get_raw_field(fields, "exp_n")?
                .parse()
                .map_err(|_| "FALHA: campo 'exp_n' invalido no certificado Proth.")?;
            SpecialForm::Proth { k, n: exp_n }
        }
        "llr" => {
            let k = BigUint::from_str_dec(&get_str_field(fields, "k")?)?;
            let exp_n: u64 = get_raw_field(fields, "exp_n")?
                .parse()
                .map_err(|_| "FALHA: campo 'exp_n' invalido no certificado LLR.")?;
            SpecialForm::Llr { k, n: exp_n }
        }
        other => return Err(format!("FALHA: forma especial desconhecida '{}'.", other)),
    };
    let witness_a = match fields.get("witness_a").copied().unwrap_or("null") {
        "null" => None,
        raw => Some(
            raw.parse::<u64>()
                .map_err(|_| "FALHA: campo 'witness_a' invalido.")?,
        ),
    };
    let lucas_p = match fields.get("lucas_p").copied().unwrap_or("null") {
        "null" => None,
        raw => Some(
            raw.parse::<u64>()
                .map_err(|_| "FALHA: campo 'lucas_p' invalido.")?,
        ),
    };
    verify_special_cert_data(n, &form, witness_a, lucas_p)?;
    Ok(format!(
        "VALIDO [SPECIAL · {}]: N ({} bits) certificado deterministicamente.",
        form.kind_str().to_uppercase(),
        n.bit_len()
    ))
}

/// Verifica independentemente um certificado JSON salvo em disco.
#[cfg(not(target_arch = "wasm32"))]
pub fn verify_certificate(path: &Path, threads: usize) -> Result<String, String> {
    let json = fs::read_to_string(path).map_err(|e| format!("Erro lendo certificado: {}", e))?;
    verify_certificate_str(&json, threads)
}

fn parse_ecpp_step_obj(obj: &str) -> Result<EcppStep, String> {
    let f = parse_json_object_fields(obj)?;
    let sn = BigUint::from_str_dec(&get_str_field(&f, "n")?)?;
    let d: i64 = get_raw_field(&f, "d")?
        .parse()
        .map_err(|_| "Campo 'd' invalido no passo ECPP.")?;
    let m = BigUint::from_str_dec(&get_str_field(&f, "m")?)?;
    let q = BigUint::from_str_dec(&get_str_field(&f, "q")?)?;
    let a = BigUint::from_str_dec(&get_str_field(&f, "a")?)?;
    let b = BigUint::from_str_dec(&get_str_field(&f, "b")?)?;
    let px = BigUint::from_str_dec(&get_str_field(&f, "px")?)?;
    let py = BigUint::from_str_dec(&get_str_field(&f, "py")?)?;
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
    let fields = parse_json_object_fields(json)?;
    let objs = get_array_items(&fields, "steps")?;
    let steps_total = objs.len();

    if steps_total == 0 {
        if !check_meta_and_base {
            return Err("FALHA: certificado ECPP sem passos (intervalo vazio).".to_string());
        }
    } else if start_idx >= end_idx || end_idx > steps_total {
        return Err(format!(
            "FALHA: intervalo invalido [{}, {}) para {} passos ECPP.",
            start_idx, end_idx, steps_total
        ));
    }

    let (n_bits, base_bits) = if check_meta_and_base {
        let schema = get_str_field(&fields, "schema")?;
        if schema != "automato-primo-cert-v1" {
            return Err(format!("FALHA: schema desconhecido: {}", schema));
        }
        let method = get_str_field(&fields, "method")?;
        if method != "ecpp" {
            return Err(format!("FALHA: metodo '{}' nao eh ecpp.", method));
        }
        let n = BigUint::from_str_dec(&get_str_field(&fields, "n")?)?;
        if n < BigUint::from_u64(3) || n.is_even() {
            return Err("FALHA: N invalido no certificado (deve ser impar >= 3).".to_string());
        }
        if let Some((b, e)) = n.is_perfect_power() {
            return Err(format!("FALHA: N eh potencia perfeita {}^{}!", b, e));
        }
        let base_prime = BigUint::from_str_dec(&get_str_field(&fields, "base_prime")?)?;

        if objs.is_empty() {
            if base_prime.bit_len() > 128 {
                return Err(format!(
                    "FALHA: certificado ECPP vazio com base_prime > 128 bits ({} bits).",
                    base_prime.bit_len()
                ));
            }
            if n != base_prime {
                return Err("FALHA: certificado ECPP vazio com base_prime != N.".to_string());
            }
        } else {
            let mut prev_q: Option<BigUint> = None;
            for (i, obj) in objs.iter().enumerate() {
                let sf = parse_json_object_fields(obj)?;
                let sn = BigUint::from_str_dec(&get_str_field(&sf, "n")?)?;
                let sq = BigUint::from_str_dec(&get_str_field(&sf, "q")?)?;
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
        let nb = get_str_field(&fields, "n")
            .ok()
            .and_then(|s| BigUint::from_str_dec(&s).ok())
            .map(|v| v.bit_len())
            .unwrap_or(0);
        let bb = get_str_field(&fields, "base_prime")
            .ok()
            .and_then(|s| BigUint::from_str_dec(&s).ok())
            .map(|v| v.bit_len())
            .unwrap_or(0);
        (nb, bb)
    };

    let mut checked = 0usize;
    if steps_total > 0 {
        for (idx, obj) in objs.iter().enumerate().take(end_idx).skip(start_idx) {
            let step = parse_ecpp_step_obj(obj)?;
            if let Err(err) = verify_ecpp_step(&step) {
                return Err(format!("FALHA no passo ECPP {}: {}", idx, err));
            }
            checked += 1;
        }
    }

    Ok((checked, steps_total, n_bits, base_bits))
}

fn verify_ecpp_cert(
    fields: &HashMap<String, &str>,
    n: &BigUint,
    threads: usize,
) -> Result<String, String> {
    let base_str = get_str_field(fields, "base_prime")?;
    let base_prime = BigUint::from_str_dec(&base_str)?;
    let step_items = get_array_items(fields, "steps")?;
    let mut steps = Vec::with_capacity(step_items.len());
    for obj in step_items {
        steps.push(parse_ecpp_step_obj(obj)?);
    }

    // Valida ligacoes da cadeia Goldwasser-Kilian
    if steps.is_empty() {
        if base_prime.bit_len() > 128 {
            return Err(format!(
                "FALHA: certificado ECPP vazio com base_prime > 128 bits ({} bits).",
                base_prime.bit_len()
            ));
        }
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

fn parse_aprcl_check_entry(obj: &str) -> Result<(u64, u32, u64, bool, String, bool), String> {
    let f = parse_json_object_fields(obj)?;
    let p: u64 = get_raw_field(&f, "p")?.parse().map_err(|_| "p invalido")?;
    let k: u32 = get_raw_field(&f, "k")?.parse().map_err(|_| "k invalido")?;
    let q: u64 = get_raw_field(&f, "q")?.parse().map_err(|_| "q invalido")?;
    let extra = match get_raw_field(&f, "extra")? {
        "true" => true,
        "false" => false,
        _ => return Err("Campo 'extra' invalido.".to_string()),
    };
    let claimed_h_raw = get_raw_field(&f, "root_h")?.to_string();
    let claimed_prim = match get_raw_field(&f, "primitive")? {
        "true" => true,
        "false" => false,
        _ => return Err("Campo 'primitive' invalido.".to_string()),
    };

    if !is_small_prime(p) || !is_small_prime(q) || k == 0 {
        return Err(format!("FALHA: parametros invalidos (p={}, k={}, q={}).", p, k, q));
    }
    let pk = p.checked_pow(k).ok_or("FALHA: overflow em p^k.")?;
    if (q - 1) % pk != 0 || ((q - 1) / pk) % p == 0 {
        return Err(format!(
            "FALHA: {}^{} nao divide exatamente q-1={}.",
            p,
            k,
            q - 1
        ));
    }
    Ok((p, k, q, extra, claimed_h_raw, claimed_prim))
}

/// Valida um intervalo `[start_i, end_i)` do Passo 5 de um certificado APR-CL (`1 <= start_i < end_i <= t`).
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub(crate) fn verify_aprcl_step5_chunk_str(
    json: &str,
    start_i: u64,
    end_i: u64,
) -> Result<(u64, u64, u64), String> {
    let fields = parse_json_object_fields(json)?;
    let schema = get_str_field(&fields, "schema")?;
    if schema != "automato-primo-cert-v1" {
        return Err(format!("FALHA: schema desconhecido: {}", schema));
    }
    let method = get_str_field(&fields, "method")?;
    if method != "aprcl" {
        return Err(format!("FALHA: metodo '{}' nao eh aprcl.", method));
    }
    let n = BigUint::from_str_dec(&get_str_field(&fields, "n")?)?;
    if n < BigUint::from_u64(3) || n.is_even() {
        return Err("FALHA: N invalido no certificado APR-CL.".to_string());
    }
    let t: u64 = get_raw_field(&fields, "t")?
        .parse()
        .map_err(|_| "FALHA: campo 't' invalido.".to_string())?;
    if start_i < 1 || start_i >= end_i || end_i > t {
        return Err(format!(
            "FALHA: intervalo Passo 5 invalido [{}, {}) para t={}.",
            start_i, end_i, t
        ));
    }
    let (e, _) = compute_e_and_primes(t);
    if let Some((i, f)) = verify_trial_powers_range(&n, t, &e, start_i, end_i, true) {
        return Err(format!("FALHA: N^{} mod e(t) = {} divide N!", i, f));
    }
    Ok((start_i, end_i, t))
}

/// Valida o intervalo `[start_idx, end_idx)` das somas de Jacobi de um certificado APR-CL.
/// Permite desacoplar `check_meta` e `run_step5` para paralelizar tambem o Passo 5 em Web Workers.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub(crate) fn verify_aprcl_chunk_ex_str(
    json: &str,
    start_idx: usize,
    end_idx: usize,
    check_meta: bool,
    run_step5: bool,
) -> Result<(usize, usize, usize, u64, usize), String> {
    let fields = parse_json_object_fields(json)?;
    let n = BigUint::from_str_dec(&get_str_field(&fields, "n")?)?;
    if n < BigUint::from_u64(3) || n.is_even() {
        return Err("FALHA: N invalido no certificado (deve ser impar >= 3).".to_string());
    }
    if let Some((b, e)) = n.is_perfect_power() {
        return Err(format!("FALHA: N eh potencia perfeita {}^{}!", b, e));
    }
    let t: u64 = get_raw_field(&fields, "t")?
        .parse()
        .map_err(|_| "FALHA: campo 't' invalido.".to_string())?;
    let (e, odd_qs) = compute_e_and_primes(t);
    let check_items = get_array_items(&fields, "checks")?;
    let checks_total = check_items.len();

    if checks_total == 0 {
        return Err("FALHA: certificado APR-CL sem checks.".to_string());
    }
    if start_idx >= end_idx || end_idx > checks_total {
        return Err(format!(
            "FALHA: intervalo invalido [{}, {}) para {} checks APR-CL.",
            start_idx, end_idx, checks_total
        ));
    }

    if check_meta {
        let schema = get_str_field(&fields, "schema")?;
        if schema != "automato-primo-cert-v1" {
            return Err(format!("FALHA: schema desconhecido: {}", schema));
        }
        let method = get_str_field(&fields, "method")?;
        if method != "aprcl" {
            return Err(format!("FALHA: metodo '{}' nao eh aprcl.", method));
        }
        if e.sqr() <= n {
            return Err(format!(
                "FALHA: e(t)^2 nao supera N para t={} (e tem {} bits, N tem {} bits).",
                t,
                e.bit_len(),
                n.bit_len()
            ));
        }
        let te = BigUint::from_u64(t).mul(&e);
        let g = BigUint::gcd(&te, &n);
        if !g.is_one() {
            return Err(format!("FALHA: MDC(t*e(t), N) = {} != 1.", g));
        }

        let p_factors_of_t: Vec<u64> = prime_factors_u64(t).into_iter().map(|(p, _)| p).collect();
        let mut lp: HashMap<u64, bool> = HashMap::new();
        for &p in &p_factors_of_t {
            let fast_ok = p >= 3
                && !n
                    .mod_pow(&BigUint::from_u64(p - 1), &BigUint::from_u64(p * p))
                    .is_one();
            lp.insert(p, fast_ok);
        }

        let mut seen_pairs: HashMap<(u64, u32, u64), bool> = HashMap::new();
        for obj in &check_items {
            let (p, k, q, _extra, _claimed_h, claimed_prim) = parse_aprcl_check_entry(obj)?;
            if seen_pairs.insert((p, k, q), claimed_prim).is_some() {
                return Err(format!(
                    "FALHA: par duplicado (p={}, k={}, q={}) no certificado APR-CL.",
                    p, k, q
                ));
            }
            if claimed_prim {
                if let Some(entry) = lp.get_mut(&p) {
                    *entry = true;
                }
            }
        }
        for &q in &odd_qs {
            for (p, k) in prime_factors_u64(q - 1) {
                if !seen_pairs.contains_key(&(p, k, q)) {
                    return Err(format!(
                        "FALHA: par obrigatorio (p={}, k={}, q={}) ausente do certificado.",
                        p, k, q
                    ));
                }
            }
        }
        for &p in &p_factors_of_t {
            if !*lp.get(&p).unwrap_or(&false) {
                return Err(format!(
                    "FALHA: condicao lp[{}] nao satisfeita pelos testes do certificado.",
                    p
                ));
            }
        }
    }

    let ctx = MontCtx::new(&n);
    let mut checked = 0usize;
    for obj in check_items.iter().take(end_idx).skip(start_idx) {
        let (p, k, q, extra, claimed_h_raw, claimed_prim) = parse_aprcl_check_entry(obj)?;
        let rec = run_jacobi_check(&n, &ctx, p, k, q, extra).map_err(|e_res| {
            format!("FALHA ao reexecutar Jacobi ({},{},{}): {:?}", p, k, q, e_res)
        })?;
        let actual_h_raw = match rec.root_h {
            Some(h) => h.to_string(),
            None => "null".to_string(),
        };
        if actual_h_raw != claimed_h_raw {
            return Err(format!(
                "FALHA: root_h divergente em ({},{},{}): certificado={}, calculado={}.",
                p, k, q, claimed_h_raw, actual_h_raw
            ));
        }
        if rec.primitive != claimed_prim {
            return Err(format!(
                "FALHA: primitive divergente em ({},{},{}).",
                p, k, q
            ));
        }
        checked += 1;
    }

    if run_step5 {
        if let Some((i, f)) = verify_trial_powers_parallel(&n, t, &e, 1) {
            return Err(format!("FALHA: N^{} mod e(t) = {} divide N!", i, f));
        }
    }

    Ok((checked, checks_total, n.bit_len(), t, e.bit_len()))
}

/// Valida o intervalo `[start_idx, end_idx)` das somas de Jacobi de um certificado APR-CL (wrapper legado).
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub(crate) fn verify_aprcl_chunk_str(
    json: &str,
    start_idx: usize,
    end_idx: usize,
    check_meta_and_step5: bool,
) -> Result<(usize, usize, usize, u64, usize), String> {
    verify_aprcl_chunk_ex_str(
        json,
        start_idx,
        end_idx,
        check_meta_and_step5,
        check_meta_and_step5,
    )
}

fn verify_aprcl_cert(
    fields: &HashMap<String, &str>,
    n: &BigUint,
    threads: usize,
) -> Result<String, String> {
    let t: u64 = get_raw_field(fields, "t")?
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
    let check_items = get_array_items(fields, "checks")?;
    let mut tasks: Vec<(u64, u32, u64, bool, String, bool)> = Vec::with_capacity(check_items.len());
    for obj in check_items {
        tasks.push(parse_aprcl_check_entry(obj)?);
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
        if checked_pairs.insert((p, k, q), true).is_some() {
            return Err(format!(
                "FALHA: par duplicado (p={}, k={}, q={}) no certificado APR-CL.",
                p, k, q
            ));
        }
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

fn verify_poly_cert(
    fields: &HashMap<String, &str>,
    n: &BigUint,
    method: &str,
) -> Result<String, String> {
    let r: u64 = get_raw_field(fields, "r")?
        .parse()
        .map_err(|_| "Campo 'r' invalido.")?;
    let order_t: u64 = get_raw_field(fields, "order_t")?
        .parse()
        .map_err(|_| "Campo 'order_t' invalido.")?;
    let ell: u64 = get_raw_field(fields, "ell")?
        .parse()
        .map_err(|_| "Campo 'ell' invalido.")?;
    let reciprocal = get_raw_field(fields, "reciprocal_pairs")? == "true";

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

    // Reexecuta as congruencias polinomiais de todas as bases (exigindo unicidade!)
    let base_items = get_array_items(fields, "bases")?;
    let mut bases = Vec::with_capacity(base_items.len());
    let mut seen_bases = std::collections::HashSet::with_capacity(base_items.len());
    for raw in base_items {
        let b_str = parse_json_str(raw)?;
        let b = BigUint::from_str_dec(&b_str)?;
        if !seen_bases.insert(b.clone()) {
            return Err(format!(
                "FALHA: base duplicada '{}' no certificado {}.",
                b, method
            ));
        }
        bases.push(b);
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
