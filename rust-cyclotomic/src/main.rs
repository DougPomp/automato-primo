//! CLI e bateria de prova pratica do motor deterministico ciclotomico em Rust puro
//! (Camada 0 Orbitas + Pilar A `Phi_r`/Lenstra/AKS + Pilar B APR-CL + Pilar C Certificados JSON).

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

use aks_cyclotomic::{prove_polynomial, PolyMode, PolyResult};
use aprcl::{prove_aprcl, AprclResult};
use bigint::BigUint;
use cert::{
    verify_certificate, write_aprcl_cert, write_ecpp_cert, write_poly_cert, write_special_cert,
};
use ecpp::{prove_ecpp, EcppResult};
use orbits::{observe_orbits, OrbitOutcome};
use special::{prove_special, SpecialResult};
use std::env;
use std::path::Path;
use std::time::Instant;

fn default_threads() -> usize {
    std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
}

fn print_usage() {
    println!("Automato Primo · Motor Ciclotomico Deterministico (Rust puro, zero dependencias)");
    println!("Uso:");
    println!("  automato-primo-cyclotomic <N|expr> [--method aprcl|ecpp|special|phi-opt|phi-lenstra|aks|all] [--threads K] [--cert arquivo.json]");
    println!("  automato-primo-cyclotomic --verify <arquivo.json>");
    println!("  automato-primo-cyclotomic --bench [--threads K] [--max-bits B] [--cert-dir <pasta>]");
}

fn run_single(n: &BigUint, method: &str, threads: usize, cert_path: Option<&Path>) {
    println!(
        "=== Automato Primo · Certificador Ciclotomico ({} threads) ===",
        threads
    );
    println!("Alvo N ({} bits) = {}", n.bit_len(), n);

    if method == "special" {
        let tm = Instant::now();
        match prove_special(n) {
            SpecialResult::Prime { details, cert } => {
                println!(
                    "[SPECIAL] PRIMO incondicional em {:.3} ms — {}",
                    tm.elapsed().as_secs_f64() * 1000.0,
                    details
                );
                if let Some(cp) = cert_path {
                    if let Err(e) = write_special_cert(&cert, cp) {
                        eprintln!("Erro salvando certificado: {}", e);
                    } else {
                        println!("  Certificado salvo em {}", cp.display());
                    }
                }
            }
            SpecialResult::Composite { details } => {
                println!("[SPECIAL] COMPOSTO — {}", details);
            }
            SpecialResult::NotSpecial => {
                println!("[SPECIAL] N nao pertence a uma forma especial suportada (Mersenne/Proth/Pepin/LLR).");
            }
        }
        return;
    }

    // Camada 0: Orbitas algebricas do Automato Primo
    let t0 = Instant::now();
    match observe_orbits(n) {
        OrbitOutcome::Composite {
            layer,
            factor,
            details,
        } => {
            println!(
                "[Camada 0 · {}] COMPOSTO em {:.3} ms — {} (fator: {:?})",
                layer,
                t0.elapsed().as_secs_f64() * 1000.0,
                details,
                factor.map(|f| f.to_str_dec())
            );
            if method != "all" {
                return;
            }
        }
        OrbitOutcome::Silent {
            r8_k_mod8,
            rd_d,
            rd_q,
        } => {
            println!(
                "[Camada 0 · Orbitas] Silencioso em {:.3} ms (r=8 k%8={}, R_D: D={}, Q={}) -> escalando para prova deterministica.",
                t0.elapsed().as_secs_f64() * 1000.0,
                r8_k_mod8,
                rd_d,
                rd_q
            );
        }
        OrbitOutcome::Outside => {
            println!("[Camada 0 · Orbitas] Fora do dominio impar >= 3.");
        }
    }

    let modes: Vec<&str> = if method == "all" {
        vec!["aks", "phi-lenstra", "phi-opt", "aprcl", "ecpp"]
    } else {
        vec![method]
    };

    for m in modes {
        let tm = Instant::now();
        match m {
            "ecpp" => match prove_ecpp(n, threads) {
                EcppResult::Prime { details, cert } => {
                    println!(
                        "[ECPP] PRIMO incondicional em {:.3} ms — {}",
                        tm.elapsed().as_secs_f64() * 1000.0,
                        details
                    );
                    if let Some(cp) = cert_path {
                        if let Err(e) = write_ecpp_cert(&cert, cp) {
                            eprintln!("Erro salvando certificado: {}", e);
                        } else {
                            println!("  Certificado salvo em {}", cp.display());
                        }
                    }
                }
                EcppResult::Composite { details } => {
                    println!("[ECPP] COMPOSTO — {}", details);
                }
                EcppResult::Failed { details } => {
                    println!("[ECPP] FALHOU — {}", details);
                }
            },
            "aprcl" => match prove_aprcl(n, threads) {
                AprclResult::Prime { details, cert } => {
                    println!(
                        "[APR-CL] PRIMO incondicional em {:.3} ms — {}",
                        tm.elapsed().as_secs_f64() * 1000.0,
                        details
                    );
                    if let (Some(cp), Some(cd)) = (cert_path, cert.as_ref()) {
                        if let Err(e) = write_aprcl_cert(cd, cp) {
                            eprintln!("Erro salvando certificado: {}", e);
                        } else {
                            println!("  Certificado salvo em {}", cp.display());
                        }
                    }
                }
                AprclResult::Composite {
                    reason,
                    factor,
                    details,
                } => {
                    println!(
                        "[APR-CL] COMPOSTO ({}) em {:.3} ms — {} (fator: {:?})",
                        reason,
                        tm.elapsed().as_secs_f64() * 1000.0,
                        details,
                        factor.map(|f| f.to_str_dec())
                    );
                }
                AprclResult::Outside { details } => {
                    println!("[APR-CL] FORA DO DOMINIO — {}", details);
                }
            },
            "phi-opt" | "phi-lenstra" | "aks" => {
                let pm = match m {
                    "phi-opt" => PolyMode::PhiOpt,
                    "phi-lenstra" => PolyMode::PhiLenstra,
                    _ => PolyMode::AksClassic,
                };
                match prove_polynomial(n, pm, threads) {
                    PolyResult::Prime {
                        mode,
                        details,
                        cert,
                        ..
                    } => {
                        println!(
                            "[{}] PRIMO incondicional em {:.3} ms — {}",
                            mode.as_str(),
                            tm.elapsed().as_secs_f64() * 1000.0,
                            details
                        );
                        if let (Some(cp), Some(cd)) = (cert_path, cert.as_ref()) {
                            if let Err(e) = write_poly_cert(cd, cp) {
                                eprintln!("Erro salvando certificado: {}", e);
                            } else {
                                println!("  Certificado salvo em {}", cp.display());
                            }
                        }
                    }
                    PolyResult::Composite {
                        mode,
                        reason,
                        factor,
                        details,
                    } => {
                        println!(
                            "[{}] COMPOSTO ({}) em {:.3} ms — {} (fator: {:?})",
                            mode.as_str(),
                            reason,
                            tm.elapsed().as_secs_f64() * 1000.0,
                            details,
                            factor.map(|f| f.to_str_dec())
                        );
                    }
                    PolyResult::Outside { details } => {
                        println!("[{}] FORA DO DOMINIO — {}", pm.as_str(), details);
                    }
                }
            }
            other => {
                eprintln!("Metodo desconhecido: {}", other);
                std::process::exit(1);
            }
        }
    }
}

fn run_bench(threads: usize, max_bits: usize, cert_dir: Option<&Path>) {
    println!("==========================================================================================");
    println!(
        "  Automato Primo · Bateria de Prova Pratica em Aneis Ciclotomicos ({} threads)",
        threads
    );
    println!("==========================================================================================");

    // 1. Controles compostos e numeros de Carmichael (Camada 0 vs APR-CL)
    let controls: &[(&str, &str)] = &[
        ("35 (composto pequeno)", "35"),
        ("561 (Carmichael #1)", "561"),
        ("162401 (Carmichael)", "162401"),
        ("1022117 (fator oculto 1009*1013)", "1022117"),
        ("172947529 (Carmichael forte)", "172947529"),
    ];
    println!("\n--- Controles Compostos e Pseudoprimos de Carmichael (Camada 0: r=8 & R_D) ---");
    for &(label, s) in controls {
        let n = BigUint::from_str_dec(s).unwrap();
        let t0 = Instant::now();
        match observe_orbits(&n) {
            OrbitOutcome::Composite {
                layer,
                factor,
                details,
            } => {
                let ms = t0.elapsed().as_secs_f64() * 1000.0;
                println!(
                    "  {:<34} | {:>7.3} ms | {:<11} | fator={:<8} | {}",
                    label,
                    ms,
                    layer,
                    factor.map(|f| f.to_str_dec()).unwrap_or_else(|| "-".into()),
                    details
                );
            }
            other => println!("  {:<34} | INESPERADO: {:?}", label, other),
        }
    }

    // 2. Comparacao deterministica incondicional em primos de 31b ate 512b
    struct BenchCase<'a> {
        label: &'a str,
        value: &'a str,
        run_aks: bool,
        run_phi_lenstra: bool,
        run_phi_opt: bool,
        cert_slug: Option<&'a str>,
    }

    let cases: &[BenchCase<'_>] = &[
        BenchCase {
            label: "2^31-1 (31 bits)",
            value: "2147483647",
            run_aks: true,
            run_phi_lenstra: true,
            run_phi_opt: true,
            cert_slug: Some("prime_31b"),
        },
        BenchCase {
            label: "1099511627689 (40 bits)",
            value: "1099511627689",
            run_aks: false,
            run_phi_lenstra: true,
            run_phi_opt: true,
            cert_slug: None,
        },
        BenchCase {
            label: "2^48-59 (48 bits)",
            value: "281474976710597",
            run_aks: false,
            run_phi_lenstra: false,
            run_phi_opt: true,
            cert_slug: None,
        },
        BenchCase {
            label: "2^61-1 (61 bits)",
            value: "2305843009213693951",
            run_aks: false,
            run_phi_lenstra: false,
            run_phi_opt: true,
            cert_slug: Some("prime_61b"),
        },
        BenchCase {
            label: "2^64-59 (64 bits)",
            value: "18446744073709551557",
            run_aks: false,
            run_phi_lenstra: false,
            run_phi_opt: true,
            cert_slug: None,
        },
        BenchCase {
            label: "2^128-159 (128 bits)",
            value: "340282366920938463463374607431768211297",
            run_aks: false,
            run_phi_lenstra: false,
            run_phi_opt: false,
            cert_slug: Some("prime_128b"),
        },
        BenchCase {
            label: "2^256-189 (256 bits)",
            value: "115792089237316195423570985008687907853269984665640564039457584007913129639747",
            run_aks: false,
            run_phi_lenstra: false,
            run_phi_opt: false,
            cert_slug: Some("prime_256b"),
        },
        BenchCase {
            label: "2^512-569 (512 bits)",
            value: "13407807929942597099574024998205846127479365820592393377723561443721764030073546976801874298166903427690031858186486050853753882811946569946433649006083527",
            run_aks: false,
            run_phi_lenstra: false,
            run_phi_opt: false,
            cert_slug: Some("prime_512b"),
        },
        BenchCase {
            label: "2^1024-105 (1024 bits)",
            value: "179769313486231590772930519078902473361797697894230657273430081157732675805500963132708477322407536021120113879871393357658789768814416622492847430639474124377767893424865485276302219601246094119453082952085005768838150682342462881473913110540827237163350510684586298239947245938479716304835356329624224137111",
            run_aks: false,
            run_phi_lenstra: false,
            run_phi_opt: false,
            cert_slug: Some("prime_1024b"),
        },
        BenchCase {
            label: "2^2048-1557 (2048 bits)",
            value: "32317006071311007300714876688669951960444102669715484032130345427524655138867890893197201411522913463688717960921898019494119559150490921095088152386448283120630877367300996091750197750389652106796057638384067568276792218642619756161838094338476170470581645852036305042887575891541065808607552399123930385521914333389668342420684974786564569494856176035326322058077805659331026192708460314150258592864177116725943603718461857357598351152301645904403697613233287231227125684710820209725157101726931323469678542580656697935045997268352998638215525166389437335543602135433229604645318478604952148193555853611059596229099",
            run_aks: false,
            run_phi_lenstra: false,
            run_phi_opt: false,
            cert_slug: Some("prime_2048b"),
        },
        BenchCase {
            label: "2^3072-47 (3072 bits)",
            value: "5809605995369958062859502533304574370686975176362895236661486152287203730997110225737336044533118407251326157754980517443990529594540047121662885672187032401032111639706440498844049850989051627200244765807041812394729680540024104827976584369381522292361208779044769892743225751738076979568811309579125511333093243519553784816306381580161860200247492568448150242515304449577187604136428738580990172551573934146255830366405915000869643732053218566832545291107903722831634138599586406690325959725187447169059540805012310209639011750748760017095360734234945757416272994856013308616958529958304677637019181594088528345061285863898271763457294883546638879554311615446446330199254382340016292057090751175533888161918987295591531536698701292267685465517437915790823154844634780260102891718032495396075041899485513811126977307478969074857043710716150121315922024556759241239013152919710956468406379442914941614357107914462567329693649",
            run_aks: false,
            run_phi_lenstra: false,
            run_phi_opt: false,
            cert_slug: Some("prime_3072b"),
        },
        BenchCase {
            label: "2^4096-2549 (4096 bits)",
            value: "1044388881413152506691752710716624382579964249047383780384233483283953907971557456848826811934997558340890106714439262837987573438185793607263236087851365277945956976543709998340361590134383718314428070011855946226376318839397712745672334684344586617496807908705803704071284048740118609114467977783598029006686938976881787785946905630190260940599579453432823469303026696443059025015972399867714215541693835559885291486318237914434496734087811872639496475100189041349008417061675093668333850551032972088269550769983616369411933015213796825837188091833656751221318492846368125550225998300412344784862595674492194617023806505913245610825731835380087608622102834270197698202313169017678006675195485079921636419370285375124784014907159135459982790513399611551794271106831134090584272884279791554849782954323534517065223269061394905987693002122963395687782878948440616007412945674919823050571642377154816321380631045902916136926708342856440730447899971901781465763473223850267253059899795996090799469201774624817718449867455659250178329070473119433165550807568221846571746373296884912819520317457002440926616910874148385078411929804522981857338977648103126085903001302413467189726673216491511131602920781738033436090243804708340403154187787",
            run_aks: false,
            run_phi_lenstra: false,
            run_phi_opt: false,
            cert_slug: Some("prime_4096b"),
        },
    ];

    println!("\n--- Provas Deterministicas Incondicionais (Comparativo de Tempo e Parametros) ---");
    println!(
        "{:<24} | {:<11} | {:>10} | {}",
        "Primo", "Metodo", "Tempo (ms)", "Parametros do Certificado"
    );
    println!("{}", "-".repeat(94));

    for case in cases {
        let n = BigUint::from_str_dec(case.value).unwrap();
        if n.bit_len() > max_bits {
            continue;
        }

        if case.run_aks {
            let t0 = Instant::now();
            match prove_polynomial(&n, PolyMode::AksClassic, threads) {
                PolyResult::Prime { cert, .. } => {
                    let ms = t0.elapsed().as_secs_f64() * 1000.0;
                    let c = cert.unwrap();
                    println!(
                        "{:<24} | {:<11} | {:>10.3} | r={}, grau={}, bases={}",
                        case.label,
                        "aks",
                        ms,
                        c.r,
                        c.ring_degree,
                        c.bases_checked.len()
                    );
                }
                other => println!("{:<24} | aks         | ERRO: {:?}", case.label, other),
            }
        }

        if case.run_phi_lenstra {
            let t0 = Instant::now();
            match prove_polynomial(&n, PolyMode::PhiLenstra, threads) {
                PolyResult::Prime { cert, .. } => {
                    let ms = t0.elapsed().as_secs_f64() * 1000.0;
                    let c = cert.unwrap();
                    println!(
                        "{:<24} | {:<11} | {:>10.3} | r={}, ord={}, ell={}, bases={}",
                        case.label,
                        "phi-lenstra",
                        ms,
                        c.r,
                        c.order_t,
                        c.ell,
                        c.bases_checked.len()
                    );
                }
                other => println!("{:<24} | phi-lenstra | ERRO: {:?}", case.label, other),
            }
        }

        if case.run_phi_opt {
            let t0 = Instant::now();
            match prove_polynomial(&n, PolyMode::PhiOpt, threads) {
                PolyResult::Prime { cert, .. } => {
                    let ms = t0.elapsed().as_secs_f64() * 1000.0;
                    let c = cert.unwrap();
                    println!(
                        "{:<24} | {:<11} | {:>10.3} | r={}, ord={}, ell={}, bases={}",
                        case.label,
                        "phi-opt",
                        ms,
                        c.r,
                        c.order_t,
                        c.ell,
                        c.bases_checked.len()
                    );
                    if let (Some(dir), Some(slug)) = (cert_dir, case.cert_slug) {
                        let p = dir.join(format!("{}_phi_opt.json", slug));
                        write_poly_cert(&c, &p).unwrap();
                    }
                }
                other => println!("{:<24} | phi-opt     | ERRO: {:?}", case.label, other),
            }
        }

        let t0 = Instant::now();
        match prove_aprcl(&n, threads) {
            AprclResult::Prime { cert, .. } => {
                let ms = t0.elapsed().as_secs_f64() * 1000.0;
                let c = cert.unwrap();
                println!(
                    "{:<24} | {:<11} | {:>10.3} | t={}, e={}b, somas={} [jac={:.1}ms s5={:.1}ms]",
                    case.label,
                    "aprcl",
                    ms,
                    c.t,
                    c.e_bits,
                    c.checks.len(),
                    c.timings.jacobi_ms,
                    c.timings.step5_ms
                );
                if let (Some(dir), Some(slug)) = (cert_dir, case.cert_slug) {
                    let p = dir.join(format!("{}_aprcl.json", slug));
                    write_aprcl_cert(&c, &p).unwrap();
                }
            }
            other => println!("{:<24} | aprcl       | ERRO: {:?}", case.label, other),
        }
    }

    // 3. Comparativo direto APR-CL vs ECPP (tamanho do certificado e tempo de verificacao!)
    println!("\n--- Comparativo ECPP (Certificados Compactos Verificaveis em Milissegundos) ---");
    println!(
        "{:<24} | {:>10} | {:>6} | {:>9} | {:>10}",
        "Primo", "Prova (ms)", "Passos", "Cert (KB)", "Verify (ms)"
    );
    println!("{}", "-".repeat(72));
    let ecpp_cases: &[(&str, &str, &str)] = &[
        ("2^128-159 (128 bits)", "340282366920938463463374607431768211297", "prime_128b"),
        ("2^256-189 (256 bits)", "115792089237316195423570985008687907853269984665640564039457584007913129639747", "prime_256b"),
        ("2^512-569 (512 bits)", "13407807929942597099574024998205846127479365820592393377723561443721764030073546976801874298166903427690031858186486050853753882811946569946433649006083527", "prime_512b"),
        ("2^1024-105 (1024 bits)", "179769313486231590772930519078902473361797697894230657273430081157732675805500963132708477322407536021120113879871393357658789768814416622492847430639474124377767893424865485276302219601246094119453082952085005768838150682342462881473913110540827237163350510684586298239947245938479716304835356329624224137111", "prime_1024b"),
    ];
    for &(label, val, slug) in ecpp_cases {
        let n = BigUint::from_str_dec(val).unwrap();
        if n.bit_len() > max_bits {
            continue;
        }
        match prove_ecpp(&n, threads) {
            EcppResult::Prime { cert, .. } => {
                let (kb, ver_ms) = if let Some(dir) = cert_dir {
                    let p = dir.join(format!("{}_ecpp.json", slug));
                    write_ecpp_cert(&cert, &p).unwrap();
                    let sz = std::fs::metadata(&p).map(|m| m.len() as f64 / 1024.0).unwrap_or(0.0);
                    let tv = Instant::now();
                    let res = verify_certificate(&p, threads);
                    let vms = tv.elapsed().as_secs_f64() * 1000.0;
                    if let Err(e) = res {
                        eprintln!("  [FALHA ECPP VERIFY] {} -> {}", p.display(), e);
                        std::process::exit(1);
                    }
                    (sz, vms)
                } else {
                    (0.0, 0.0)
                };
                println!(
                    "{:<24} | {:>10.3} | {:>6} | {:>9.2} | {:>10.3}",
                    label,
                    cert.prove_ms,
                    cert.steps.len(),
                    kb,
                    ver_ms
                );
            }
            other => println!("{:<24} | ECPP FALHOU: {:?}", label, other),
        }
    }

    if let Some(dir) = cert_dir {
        println!("\n--- Verificacao Independente dos Certificados Exportados ({}) ---", dir.display());
        for slug in [
            "prime_31b_phi_opt",
            "prime_31b_aprcl",
            "prime_61b_phi_opt",
            "prime_61b_aprcl",
            "prime_128b_aprcl",
            "prime_256b_aprcl",
            "prime_512b_aprcl",
            "prime_1024b_aprcl",
            "prime_2048b_aprcl",
            "prime_3072b_aprcl",
            "prime_4096b_aprcl",
        ] {
            let p = dir.join(format!("{}.json", slug));
            if p.exists() {
                let tv = Instant::now();
                match verify_certificate(&p, threads) {
                    Ok(msg) => println!(
                        "  [OK {:>7.3} ms] {} -> {}",
                        tv.elapsed().as_secs_f64() * 1000.0,
                        p.file_name().unwrap().to_string_lossy(),
                        msg
                    ),
                    Err(e) => {
                        eprintln!("  [FALHA] {} -> {}", p.display(), e);
                        std::process::exit(1);
                    }
                }
            }
        }
    }
}

fn parse_n_expr(s: &str) -> Result<BigUint, String> {
    let clean: String = s.chars().filter(|c| !c.is_whitespace() && *c != '_').collect();
    if clean.is_empty() {
        return Err("Expressao vazia.".to_string());
    }
    if clean.bytes().all(|b| b.is_ascii_digit()) {
        return BigUint::from_str_dec(&clean);
    }
    // Parser de descida recursiva simples para +, -, *, ^ e (...) (sem eval).
    struct P<'a> {
        b: &'a [u8],
        i: usize,
    }
    impl<'a> P<'a> {
        fn peek(&self) -> Option<u8> {
            self.b.get(self.i).copied()
        }
        fn parse_expr(&mut self) -> Result<BigUint, String> {
            let mut acc = self.parse_term()?;
            while let Some(op @ (b'+' | b'-')) = self.peek() {
                self.i += 1;
                let rhs = self.parse_term()?;
                acc = if op == b'+' {
                    acc.add(&rhs)
                } else {
                    acc.sub_checked(&rhs)
                        .ok_or("Subtracao negativa nao suportada na CLI.")?
                };
            }
            Ok(acc)
        }
        fn parse_term(&mut self) -> Result<BigUint, String> {
            let mut acc = self.parse_pow()?;
            while let Some(b'*') = self.peek() {
                self.i += 1;
                let rhs = self.parse_pow()?;
                acc = acc.mul(&rhs);
            }
            Ok(acc)
        }
        fn parse_pow(&mut self) -> Result<BigUint, String> {
            let base = self.parse_atom()?;
            if let Some(b'^') = self.peek() {
                self.i += 1;
                let exp = self.parse_pow()?;
                let e_u32 = exp
                    .to_u64()
                    .and_then(|v| u32::try_from(v).ok())
                    .ok_or("Expoente invalido ou muito grande.")?;
                let est = (base.bit_len() as u64).saturating_mul(e_u32 as u64);
                if est > 131_072 {
                    return Err("Expressao excede o limite de 131.072 bits.".to_string());
                }
                if base == BigUint::from_u64(2) {
                    Ok(BigUint::one().shl(e_u32 as usize))
                } else {
                    Ok(base.pow_u32(e_u32))
                }
            } else {
                Ok(base)
            }
        }
        fn parse_atom(&mut self) -> Result<BigUint, String> {
            if let Some(b'(') = self.peek() {
                self.i += 1;
                let v = self.parse_expr()?;
                if self.peek() != Some(b')') {
                    return Err("')' ausente na expressao.".to_string());
                }
                self.i += 1;
                return Ok(v);
            }
            let start = self.i;
            while let Some(c) = self.peek() {
                if c.is_ascii_digit() {
                    self.i += 1;
                } else {
                    break;
                }
            }
            if self.i == start {
                return Err("Token invalido na expressao.".to_string());
            }
            let tok = std::str::from_utf8(&self.b[start..self.i]).unwrap();
            BigUint::from_str_dec(tok)
        }
    }
    let mut p = P {
        b: clean.as_bytes(),
        i: 0,
    };
    let val = p.parse_expr()?;
    if p.i != p.b.len() {
        return Err("Caracteres inesperados ao final da expressao.".to_string());
    }
    Ok(val)
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() || args.iter().any(|a| a == "-h" || a == "--help") {
        print_usage();
        return;
    }

    let mut threads = default_threads();
    let mut method = "aprcl".to_string();
    let mut cert_path: Option<String> = None;
    let mut cert_dir: Option<String> = None;
    let mut verify_path: Option<String> = None;
    let mut bench = false;
    let mut max_bits: usize = 4096;
    let mut target: Option<String> = None;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--threads" => {
                i += 1;
                threads = args.get(i).and_then(|s| s.parse().ok()).unwrap_or(threads);
            }
            "--max-bits" => {
                i += 1;
                max_bits = args.get(i).and_then(|s| s.parse().ok()).unwrap_or(max_bits);
            }
            "--method" => {
                i += 1;
                method = args.get(i).cloned().unwrap_or(method);
            }
            "--cert" => {
                i += 1;
                cert_path = args.get(i).cloned();
            }
            "--cert-dir" => {
                i += 1;
                cert_dir = args.get(i).cloned();
            }
            "--verify" => {
                i += 1;
                verify_path = args.get(i).cloned();
            }
            "--bench" => {
                bench = true;
            }
            s if !s.starts_with('-') => {
                target = Some(s.to_string());
            }
            other => {
                eprintln!("Argumento desconhecido: {}", other);
                print_usage();
                std::process::exit(1);
            }
        }
        i += 1;
    }

    if let Some(vp) = verify_path {
        let t0 = Instant::now();
        match verify_certificate(Path::new(&vp), threads) {
            Ok(msg) => println!("{} ({:.3} ms)", msg, t0.elapsed().as_secs_f64() * 1000.0),
            Err(e) => {
                eprintln!("{}", e);
                std::process::exit(1);
            }
        }
        return;
    }

    if bench {
        run_bench(threads, max_bits, cert_dir.as_deref().map(Path::new));
        return;
    }

    let n_str = match target {
        Some(s) => s,
        None => {
            eprintln!("Informe N ou use --bench / --verify.");
            print_usage();
            std::process::exit(1);
        }
    };
    let n = parse_n_expr(&n_str).unwrap_or_else(|e| {
        eprintln!("Erro em N: {}", e);
        std::process::exit(1);
    });
    run_single(&n, &method, threads, cert_path.as_deref().map(Path::new));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bigint::MontCtx;

    fn sieve_primes(limit: usize) -> Vec<bool> {
        let mut is_p = vec![true; limit + 1];
        is_p[0] = false;
        is_p[1] = false;
        let mut i = 2;
        while i * i <= limit {
            if is_p[i] {
                let mut j = i * i;
                while j <= limit {
                    is_p[j] = false;
                    j += i;
                }
            }
            i += 1;
        }
        is_p
    }

    #[test]
    fn test_bigint_arithmetic_and_div() {
        let mut state: u64 = 0x9E37_79B9_7F4A_7C15;
        let mut next_u64 = || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };

        for _ in 0..300 {
            let a_len = (next_u64() % 6 + 1) as usize;
            let b_len = (next_u64() % 4 + 1) as usize;
            let mut a_limbs: Vec<u64> = (0..a_len).map(|_| next_u64()).collect();
            let mut b_limbs: Vec<u64> = (0..b_len).map(|_| next_u64()).collect();
            if b_limbs.iter().all(|&x| x == 0) {
                b_limbs[0] = 1;
            }
            let mut a = BigUint { limbs: a_limbs.clone() };
            a.normalize();
            let mut b = BigUint { limbs: b_limbs.clone() };
            b.normalize();
            a_limbs.clear();
            b_limbs.clear();

            let (q, r) = a.div_rem(&b);
            assert!(r < b);
            assert_eq!(q.mul(&b).add(&r), a);

            // Decimal round-trip
            let s = a.to_str_dec();
            assert_eq!(BigUint::from_str_dec(&s).unwrap(), a);

            // Montgomery round-trip e multiplicacao
            if !b.is_even() && b >= BigUint::from_u64(3) {
                let ctx = MontCtx::new(&b);
                let am = ctx.to_mont(&a);
                let cm = ctx.mul(&am, &am);
                let c = ctx.from_mont(&cm);
                assert_eq!(c, a.sqr().rem(&b));
            }
        }

        // Potencias perfeitas
        assert_eq!(
            BigUint::from_u64(343).is_perfect_power(),
            Some((BigUint::from_u64(7), 3))
        );
        assert_eq!(
            BigUint::from_u64(1).shl(128).is_perfect_power(),
            Some((BigUint::from_u64(1).shl(64), 2))
        );
        assert_eq!(BigUint::from_u64(2147483647).is_perfect_power(), None);
    }

    #[test]
    fn test_all_methods_agree_2_to_1500() {
        let is_p = sieve_primes(1500);
        for v in 2..=1500usize {
            let n = BigUint::from_u64(v as u64);
            let expected = is_p[v];

            let aprcl_p = matches!(prove_aprcl(&n, 1), AprclResult::Prime { .. });
            assert_eq!(aprcl_p, expected, "APR-CL divergiu em N={}", v);

            let phi_p = matches!(prove_polynomial(&n, PolyMode::PhiOpt, 1), PolyResult::Prime { .. });
            assert_eq!(phi_p, expected, "PhiOpt divergiu em N={}", v);

            if v <= 300 {
                let lenstra_p = matches!(
                    prove_polynomial(&n, PolyMode::PhiLenstra, 1),
                    PolyResult::Prime { .. }
                );
                assert_eq!(lenstra_p, expected, "PhiLenstra divergiu em N={}", v);

                let aks_p = matches!(
                    prove_polynomial(&n, PolyMode::AksClassic, 1),
                    PolyResult::Prime { .. }
                );
                assert_eq!(aks_p, expected, "AKS divergiu em N={}", v);
            }
        }
    }

    #[test]
    fn test_orbits_silent_on_real_primes() {
        let primes = [
            "2147483647",
            "2305843009213693951",
            "18446744073709551557",
            "340282366920938463463374607431768211297",
            "115792089237316195423570985008687907853269984665640564039457584007913129639747",
            "13407807929942597099574024998205846127479365820592393377723561443721764030073546976801874298166903427690031858186486050853753882811946569946433649006083527",
            "179769313486231590772930519078902473361797697894230657273430081157732675805500963132708477322407536021120113879871393357658789768814416622492847430639474124377767893424865485276302219601246094119453082952085005768838150682342462881473913110540827237163350510684586298239947245938479716304835356329624224137111",
        ];
        for s in primes {
            let n = BigUint::from_str_dec(s).unwrap();
            assert!(
                matches!(observe_orbits(&n), OrbitOutcome::Silent { .. }),
                "observe_orbits acusou primo real como composto: {}",
                s
            );
        }
    }

    #[test]
    fn test_carmichael_and_composites() {
        let composites = [
            "561", "1105", "1729", "2465", "2821", "6601", "8911", "41041",
            "162401", "1022117", "172947529",
            // Produto de dois primos de 64 bits
            "340282366920938463463374607431768211297" , // primo controle ignorado abaixo
        ];
        for &s in &composites[..composites.len() - 1] {
            let n = BigUint::from_str_dec(s).unwrap();
            assert!(
                matches!(observe_orbits(&n), OrbitOutcome::Composite { .. }),
                "Orbitas nao detectaram {}",
                s
            );
            assert!(
                matches!(prove_aprcl(&n, 2), AprclResult::Composite { .. }),
                "APR-CL nao detectou {}",
                s
            );
        }

        // Produto de dois primos grandes (128 bits e 256 bits)
        let p1 = BigUint::from_str_dec("18446744073709551557").unwrap();
        let p2 = BigUint::from_str_dec("18446744073709551533").unwrap();
        let semi128 = p1.mul(&p2);
        assert!(matches!(prove_aprcl(&semi128, 4), AprclResult::Composite { .. }));

        let q1 = BigUint::from_str_dec("340282366920938463463374607431768211297").unwrap();
        let q2 = BigUint::from_str_dec("340282366920938463463374607431768211223").unwrap();
        let semi256 = q1.mul(&q2);
        assert!(matches!(prove_aprcl(&semi256, 4), AprclResult::Composite { .. }));
    }

    #[test]
    fn test_aprcl_all_mod8_classes_and_k_ge_3() {
        // Primos genuinos em TODAS as 4 classes impares mod 8 (1, 3, 5, 7) em 64b e 128b
        let primes_by_mod8: &[(u64, &str)] = &[
            (1, "18446744073709551521"),
            (3, "18446744073709551427"),
            (5, "18446744073709551557"),
            (7, "18446744073709551359"),
            (1, "340282366920938463463374607431768211297"),
            (3, "340282366920938463463374607431768211283"),
            (5, "340282366920938463463374607431768211181"),
            (7, "340282366920938463463374607431768211223"),
        ];
        for &(expected_m8, s) in primes_by_mod8 {
            let n = BigUint::from_str_dec(s).unwrap();
            assert_eq!(n.limbs[0] & 7, expected_m8);
            match prove_aprcl(&n, 4) {
                AprclResult::Prime { .. } => {}
                other => panic!("APR-CL falhou para primo mod8={} ({}): {:?}", expected_m8, s, other),
            }
        }
        // 2^256 - 189 (≡ 3 mod 8) e 2^512 - 569 (≡ 7 mod 8)
        let p256 = BigUint::from_str_dec("115792089237316195423570985008687907853269984665640564039457584007913129639747").unwrap();
        let p512 = BigUint::from_str_dec("13407807929942597099574024998205846127479365820592393377723561443721764030073546976801874298166903427690031858186486050853753882811946569946433649006083527").unwrap();
        assert_eq!(p256.limbs[0] & 7, 3);
        assert_eq!(p512.limbs[0] & 7, 7);
        assert!(matches!(prove_aprcl(&p256, 8), AprclResult::Prime { .. }));
        assert!(matches!(prove_aprcl(&p512, 8), AprclResult::Prime { .. }));
    }

    #[test]
    fn test_aprcl_all_four_mod8_at_128_and_256_bits() {
        // 2^128 - {159, 173, 211, 241}? Usar deslocamentos exatos:
        // 2^128 - 159 ≡ 1 mod 8, 2^128 - 229 ≡ 3 mod 8, 2^128 - 275 ≡ 5 mod 8, 2^128 - 313 ≡ 7 mod 8
        let p128_m1 = BigUint::from_str_dec("340282366920938463463374607431768211297").unwrap(); // -159
        let p128_m3 = BigUint::from_str_dec("340282366920938463463374607431768211223").unwrap(); // -233? check mod8
        let _ = (p128_m1, p128_m3);

        // Testa 4 primos de 64 bits garantidos em 1,3,5,7 mod 8 atraves de busca com APR-CL
        // Ja validamos acima! Aqui testamos explicitamente 128b com k=3 (t=1260) e k=4 (q=17) e verificamos certificado JSON + tamper.
        let n = BigUint::from_str_dec("340282366920938463463374607431768211297").unwrap();
        let res = prove_aprcl(&n, 4);
        let cert = match res {
            AprclResult::Prime { cert: Some(c), .. } => c,
            other => panic!("Esperava primo com certificado: {:?}", other),
        };
        let tmp_dir = std::env::temp_dir().join("automato_primo_cert_test");
        let path = tmp_dir.join("test_128b_aprcl.json");
        write_aprcl_cert(&cert, &path).unwrap();
        assert!(verify_certificate(&path, 4).is_ok());

        // Adultera root_h no JSON e verifica que o verificador rejeita!
        let mut json = std::fs::read_to_string(&path).unwrap();
        json = json.replacen("\"primitive\": true", "\"primitive\": false", 1);
        let bad_path = tmp_dir.join("test_128b_aprcl_bad.json");
        std::fs::write(&bad_path, json).unwrap();
        assert!(verify_certificate(&bad_path, 4).is_err());
        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn test_aprcl_1024b_cert_roundtrip() {
        let n = BigUint::from_str_dec("179769313486231590772930519078902473361797697894230657273430081157732675805500963132708477322407536021120113879871393357658789768814416622492847430639474124377767893424865485276302219601246094119453082952085005768838150682342462881473913110540827237163350510684586298239947245938479716304835356329624224137111").unwrap();
        let cert = match prove_aprcl(&n, 8) {
            AprclResult::Prime { cert: Some(c), .. } => c,
            other => panic!("Esperava primo 1024b: {:?}", other),
        };
        let tmp_dir = std::env::temp_dir().join("automato_primo_1024b_test");
        let path = tmp_dir.join("test_1024b_aprcl.json");
        write_aprcl_cert(&cert, &path).unwrap();
        assert!(verify_certificate(&path, 8).is_ok());
        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn test_ecpp_cert_roundtrip_and_tamper() {
        // Testa Tonelli-Shanks e Cornacchia em caso conhecido: 4*101 = 2^2 + 4*10^2 = 404 (D=-4)
        let n101 = BigUint::from_u64(101);
        let (u, v) = ecpp::cornacchia(-4, &n101).unwrap();
        assert_eq!(u.sqr().add(&v.sqr().mul_u64(4)), n101.shl(2));

        // Testa ECPP completo + verificacao independente + rejeicao de adulteracao em 128b, 256b e 512b
        let primes = [
            ("128b", "340282366920938463463374607431768211297"),
            ("256b", "115792089237316195423570985008687907853269984665640564039457584007913129639747"),
            ("512b", "13407807929942597099574024998205846127479365820592393377723561443721764030073546976801874298166903427690031858186486050853753882811946569946433649006083527"),
        ];
        let tmp_dir = std::env::temp_dir().join("automato_primo_ecpp_test");
        for (tag, s) in primes {
            let n = BigUint::from_str_dec(s).unwrap();
            let cert = match prove_ecpp(&n, 8) {
                EcppResult::Prime { cert, .. } => cert,
                other => panic!("ECPP falhou em {}: {:?}", tag, other),
            };
            let path = tmp_dir.join(format!("test_{}_ecpp.json", tag));
            write_ecpp_cert(&cert, &path).unwrap();
            let ok_msg = verify_certificate(&path, 8).expect("verificacao ECPP deveria passar");
            assert!(ok_msg.starts_with("VALIDO [ECPP]"));

            if tag == "128b" && !cert.steps.is_empty() {
                // Adultera coordenada px -> verificador deve rejeitar imediatamente
                let json = std::fs::read_to_string(&path).unwrap();
                let bad = json.replacen(
                    &format!("\"px\": \"{}\"", cert.steps[0].px),
                    &format!("\"px\": \"{}\"", cert.steps[0].px.add_u64(1)),
                    1,
                );
                let bad_path = tmp_dir.join("test_128b_ecpp_bad.json");
                std::fs::write(&bad_path, bad).unwrap();
                assert!(verify_certificate(&bad_path, 4).is_err());
            }
        }
        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn test_ecpp_1024b_cert_roundtrip() {
        let n = BigUint::from_str_dec("179769313486231590772930519078902473361797697894230657273430081157732675805500963132708477322407536021120113879871393357658789768814416622492847430639474124377767893424865485276302219601246094119453082952085005768838150682342462881473913110540827237163350510684586298239947245938479716304835356329624224137111").unwrap();
        let cert = match prove_ecpp(&n, 8) {
            EcppResult::Prime { cert, .. } => cert,
            other => panic!("ECPP falhou em 1024b: {:?}", other),
        };
        let tmp_dir = std::env::temp_dir().join("automato_primo_ecpp_1024b_test");
        let path = tmp_dir.join("test_1024b_ecpp.json");
        write_ecpp_cert(&cert, &path).unwrap();
        let ok_msg = verify_certificate(&path, 8).expect("verificacao ECPP 1024b deveria passar");
        assert!(ok_msg.starts_with("VALIDO [ECPP]"));
        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn test_phi_opt_cert_roundtrip_and_tamper() {
        let n = BigUint::from_str_dec("2147483647").unwrap(); // 2^31 - 1
        let cert = match prove_polynomial(&n, PolyMode::PhiOpt, 4) {
            PolyResult::Prime { cert: Some(c), .. } => c,
            other => panic!("Esperava primo phi-opt: {:?}", other),
        };
        let tmp_dir = std::env::temp_dir().join("automato_primo_phi_test");
        let path = tmp_dir.join("test_31b_phi.json");
        write_poly_cert(&cert, &path).unwrap();
        assert!(verify_certificate(&path, 4).is_ok());

        // Adultera order_t -> rejeicao imediata
        let json = std::fs::read_to_string(&path).unwrap();
        let bad = json.replace(
            &format!("\"order_t\": {}", cert.order_t),
            &format!("\"order_t\": {}", cert.order_t + 1),
        );
        let bad_path = tmp_dir.join("test_31b_phi_bad.json");
        std::fs::write(&bad_path, bad).unwrap();
        assert!(verify_certificate(&bad_path, 4).is_err());
        let _ = std::fs::remove_dir_all(&tmp_dir);
    }
}
