# Análise Técnica e Matemática — Autômato Primo (v2)

> [!IMPORTANT]
> **Veredito Geral:** O projeto **Autômato Primo v2** é matematicamente **sólido, exato e sem falsos positivos ou falsos negativos** em todos os seus modos determinísticos, além de calibrar rigorosamente as garantias probabilísticas acima de $2^{64}$. A suíte nativa passou integralmente em Node v24.22.1 (**432 decisões exatas**, **143 verificações da sonda $r=8$** e **2.517 verificações do modo rápido**), complementada por testes independentes de fronteira em torno de $48!$ e varredura exaustiva até $200.000$.

---

## 1. Arquitetura e Fluxo de Decisão

O pacote está estruturado como uma aplicação web estática sem dependências externas (`zero-dependency`), pronta para hospedagem estática via [hosting.json](file:///C:/Users/Doug/.gemini/antigravity/brain/cf71a589-cd0b-4053-aeb9-fad30119e56b/scratch/Automato_Primo_v2/.openai/hosting.json) e com isolamento total de processamento pesado em `Web Worker`.

```mermaid
flowchart TD
    UI["Interface Principal (index.html + app.mjs)"] -->|"postMessage {n, method}"| W["Web Worker (worker.mjs)"]
    W --> D{"Triagem inicial de N"}
    D -->|"N < 2"| OUT["Fora do domínio"]
    D -->|"N = 2"| P2["Primo (2)"]
    D -->|"N > 2 par"| C2["Composto (fator 2)"]
    D -->|"Ímpar, modo rápido e N >= 2^64"| FAST["fastDecide (fast.mjs)"]
    D -->|"Demais ímpares >= 3"| R8["Sonda observeR8 (engine.mjs)"]
    R8 -->|"Resíduo != (0, 0)"| CR8["Composto (residuo_r8)"]
    R8 -->|"Silêncio (0, 0) e modo rápido"| FAST
    R8 -->|"Silêncio (0, 0) e modo laboratório"| EXACT["decide: reciprocos | aks | sinais (engine.mjs)"]
    FAST --> MAP["Mapa de Pascal mod N (mapa.mjs)"]
    EXACT --> MAP
    CR8 --> MAP
    OUT --> MAP
    P2 --> MAP
    C2 --> MAP
    MAP -->|"Resultado + até 48 células"| UI
```

| Módulo | Tamanho | Responsabilidade Principal |
| :--- | ---: | :--- |
| [engine.mjs](file:///C:/Users/Doug/.gemini/antigravity/brain/cf71a589-cd0b-4053-aeb9-fad30119e56b/scratch/Automato_Primo_v2/dist/engine.mjs) | 10,6 KB | Sonda quadrática $r=8$ e provas determinísticas polinomiais (`aks`, `sinais`, `reciprocos`) |
| [fast.mjs](file:///C:/Users/Doug/.gemini/antigravity/brain/cf71a589-cd0b-4053-aeb9-fad30119e56b/scratch/Automato_Primo_v2/dist/fast.mjs) | 4,4 KB | Miller–Rabin determinístico ($<2^{64}$), Lucas–Lehmer (Mersenne $<2^{4096}$) e MR-32 com CSPRNG |
| [mapa.mjs](file:///C:/Users/Doug/.gemini/antigravity/brain/cf71a589-cd0b-4053-aeb9-fad30119e56b/scratch/Automato_Primo_v2/dist/mapa.mjs) | 3,9 KB | Cálculo $O(1)$ dos 48 primeiros resíduos internos da linha de Pascal e arte fractal $\bmod 2$ |
| [worker.mjs](file:///C:/Users/Doug/.gemini/antigravity/brain/cf71a589-cd0b-4053-aeb9-fad30119e56b/scratch/Automato_Primo_v2/dist/worker.mjs) | 2,1 KB | Orquestração assíncrona, *throttling* de progresso (100 ms) e captura segura de falta de memória |
| [app.mjs](file:///C:/Users/Doug/.gemini/antigravity/brain/cf71a589-cd0b-4053-aeb9-fad30119e56b/scratch/Automato_Primo_v2/dist/app.mjs) | 11,4 KB | Validação de entrada, ciclo de vida do Worker, histórico de sessão e acessibilidade ARIA |
| [index.html](file:///C:/Users/Doug/.gemini/antigravity/brain/cf71a589-cd0b-4053-aeb9-fad30119e56b/scratch/Automato_Primo_v2/dist/index.html) / [style.css](file:///C:/Users/Doug/.gemini/antigravity/brain/cf71a589-cd0b-4053-aeb9-fad30119e56b/scratch/Automato_Primo_v2/dist/style.css) | 22,2 KB | Layout responsivo *dark-mode*, ícones SVG embutidos e modal explicativo |
| [math.mjs](file:///C:/Users/Doug/.gemini/antigravity/brain/cf71a589-cd0b-4053-aeb9-fad30119e56b/scratch/Automato_Primo_v2/checks/math.mjs) / [fast.mjs](file:///C:/Users/Doug/.gemini/antigravity/brain/cf71a589-cd0b-4053-aeb9-fad30119e56b/scratch/Automato_Primo_v2/checks/fast.mjs) | 8,2 KB | Suíte de verificação matemática, casos adversariais de Carmichael e fronteiras IEEE-754 / $2^{64}$ |

---

## 2. Auditoria Matemática dos Algoritmos

### 2.1. O Observador $r = 8$ ([engine.mjs](file:///C:/Users/Doug/.gemini/antigravity/brain/cf71a589-cd0b-4053-aeb9-fad30119e56b/scratch/Automato_Primo_v2/dist/engine.mjs#L6-L39))

A função `observeR8(n)` verifica a congruência do autômato cíclico de 8 células para $N = 2k + 1 \ge 3$:

$$(1 + X)^N \equiv 1 + X^{N \bmod 8} \pmod{X^8 - 1, N}$$

Em vez de elevar um vetor denso de 8 coeficientes, o código projeta o problema em $\mathbb{Z}_N[\sqrt{2}]$ computando $(2 + \sqrt{2})^k \bmod N$ e comparando com a tabela periódica `TARGET8[k % 8]`. **Essa compressão de 8 coordenadas para 2 não perde absolutamente nenhuma sensibilidade**:

1. Para todo $N$ ímpar, $2$ é invertível em $\mathbb{Z}_N$, logo pelo Teorema Chinês dos Restos:
   $$\mathbb{Z}_N[X]/(X^8 - 1) \cong \mathbb{Z}_N[X]/(X - 1) \times \mathbb{Z}_N[X]/(X + 1) \times \mathbb{Z}_N[X]/(X^2 + 1) \times \mathbb{Z}_N[X]/(X^4 + 1)$$
2. Em $(X + 1)$, a identidade vale trivialmente para todo $N$ ímpar.
3. Em $\mathbb{Z}_N[X]/(X^4 + 1)$, tomando $s = X + X^{-1} = X - X^3$ (onde $s^2 = 2$), vale $(1 + X)^{2k+1} = X^k(1 + X)(2 + s)^k$. Como $X^k(1 + X)$ é unidade em $\mathbb{Z}_N[X]/(X^4 + 1)$ (pois $(1+X)(1-X)(1+X^2) = 1 - X^4 \equiv 2$), a igualdade módulo $X^4 + 1$ equivale exatamente a $(2 + \sqrt{2})^k \equiv h_0 + h_1\sqrt{2} \pmod N$.
4. Aplicando a norma algébrica $N(a + b\sqrt{2}) = a^2 - 2b^2$ a ambos os lados de $(2 + \sqrt{2})^k \equiv h_0 + h_1\sqrt{2} \pmod N$, obtém-se automaticamente $2^{(N-1)/2} \equiv h_0^2 - 2h_1^2 = \left(\frac{2}{N}\right) \pmod N$ (que é exatamente a condição em $X^2 + 1$) e, elevando ao quadrado, $2^{N-1} \equiv 1 \pmod N$ (a condição em $X - 1$).

**Seletividade empírica:** Entre todos os $\approx 82.000$ compostos ímpares menores que $200.000$, **apenas dois** sobrevivem à sonda `observeR8`: $15.841 = 7 \times 31 \times 73$ e $162.401 = 17 \times 41 \times 233$ (ambos devidamente incluídos como controles adversariais em [math.mjs](file:///C:/Users/Doug/.gemini/antigravity/brain/cf71a589-cd0b-4053-aeb9-fad30119e56b/scratch/Automato_Primo_v2/checks/math.mjs#L65)).

---

### 2.2. As Três Provas Exatas no Laboratório ([engine.mjs](file:///C:/Users/Doug/.gemini/antigravity/brain/cf71a589-cd0b-4053-aeb9-fad30119e56b/scratch/Automato_Primo_v2/dist/engine.mjs#L193-L289))

Após descartar potências perfeitas (`perfectPower`) e divisores até $r$, todo divisor primo $p \mid N$ satisfaz $p > r$, e o limite de AKS (Agrawal–Kayal–Saxena, *Annals of Mathematics*, 2004) exige certificar $\ell + 1$ polinômios lineares $X + c$ distintos módulo $p$, onde $L = \lceil \log_2 N \rceil$ (exato para $N$ não potência de 2 via `(n - 1n).toString(2).length`), $\operatorname{ord}_r(N) > L^2$ e $\ell = \lfloor \sqrt{\varphi(r)} \cdot L \rfloor \le \varphi(r) - 1 \le r - 2 < p$:

1. **`aks` (AKS clássico):** Testa $a = 1, \dots, \ell$, que somados à classe trivial $a = 0$ fornecem $\ell + 1$ constantes distintas módulo $p$.
2. **`sinais` (Sinais opostos):** Impõe $r$ **par** e $N$ **ímpar**. O automorfismo $\sigma: X \mapsto -X$ preserva $(X^r - 1)$ porque $(-X)^r - 1 = X^r - 1$. Assim, $(X + a)^N \equiv X^N + a$ implica $(-X + a)^N \equiv (-X)^N + a \implies (X - a)^N \equiv X^N - a$. Testando $m = \lceil \ell/2 \rceil$ bases positivas, obtêm-se $2m + 1 \ge \ell + 1$ constantes $\{0, \pm 1, \dots, \pm m\}$. Como $r$ é par, $\varphi(r) \le r/2$, logo $\ell \le r/2 - 1 \implies 2m \le \ell + 1 \le r/2 < p$, garantindo que todas as classes positivas e negativas são distintas módulo todo primo $p \mid N$.
3. **`reciprocos` (Pares recíprocos — destaque algorítmico do projeto):** Funciona para **qualquer** $r$ (inclusive $r$ ímpar primo!). Aplicando o automorfismo $\tau: X \mapsto X^{-1} = X^{r-1}$ em $\mathbb{Z}_N[X]/(X^r - 1)$:
   $$(X^{-1} + a)^N = a^N X^{-N}(X + a^{-1})^N \equiv X^{-N} + a \pmod{X^r - 1, N}$$
   Multiplicando por $a^{-1} X^N$ e usando o pré-teste escalar de Fermat $a^{N-1} \equiv 1 \pmod N$ ([engine.mjs](file:///C:/Users/Doug/.gemini/antigravity/brain/cf71a589-cd0b-4053-aeb9-fad30119e56b/scratch/Automato_Primo_v2/dist/engine.mjs#L211-L215)), segue $a^{-1}a^N \equiv 1 \pmod N$, certificando $(X + a^{-1})^N \equiv X^N + a^{-1}$ gratuitamente!
   - **Prova de não-colisão módulo $p$:** Para todo $a_i, a_j \in \{2, \dots, \ell + 1\}$, temos $a_i a_j - 1 \le (r - 1)^2 - 1 < r^2$. Se $N$ é composto na etapa polinomial, todos os seus fatores primos são $\ge r + 1$, logo $N \ge (r + 1)^2 > r^2 > a_i a_j - 1 > 0$. Assim, qualquer colisão $a_i \equiv a_j^{-1} \pmod p$ implica $p \mid \gcd(a_i a_j - 1, N) \le a_i a_j - 1 < N$, sendo **obrigatoriamente** capturada como fator próprio na etapa `colisao_reciproca` ([engine.mjs](file:///C:/Users/Doug/.gemini/antigravity/brain/cf71a589-cd0b-4053-aeb9-fad30119e56b/scratch/Automato_Primo_v2/dist/engine.mjs#L203-L210))!
   - Além disso, o erro defensivo na linha 221 (`known.size < ell + 1`) é matematicamente inalcançável para entradas válidas, pois ao fim do laço $a = 2 \dots \ell + 1$ o conjunto `known` contém no mínimo $\{0, 2, 3, \dots, \ell + 1\}$, de cardinalidade $\ge \ell + 1$.

---

### 2.3. Quadrado Cíclico via Kronecker Hexadecimal ([engine.mjs](file:///C:/Users/Doug/.gemini/antigravity/brain/cf71a589-cd0b-4053-aeb9-fad30119e56b/scratch/Automato_Primo_v2/dist/engine.mjs#L152-L168))

Em `squareCyclic`, os $r$ coeficientes são empacotados em um único `BigInt` hexadecimal de largura fixa `width = (BigInt(r) * (n - 1n)**2n).toString(16).length`.
- Como $16^{\text{width}} > r(N - 1)^2$ vale estritamente (mesmo quando $r(N-1)^2$ é potência exata de 16), não ocorre transporte (*carry*) entre blocos vizinhos.
- O uso de base $16$ (potência de $2$) torna `.toString(16)` e `BigInt("0x...")` lineares $O(r \log N)$ internamente na V8, delegando a convolução à multiplicação subquadrática nativa (Karatsuba / Toom-Cook / FFT) de `BigInt`.
- **Ganho medido:** Para $r = 1.609$ e $N$ de 40 bits, `squareCyclic` executa **60,3× mais rápido** que a convolução quadrática direta em `BigInt` ($63{,}8\text{ ms}$ contra $3.850{,}3\text{ ms}$ em 20 iterações).

---

### 2.4. Mapa da Linha de Pascal e Modo Rápido ([mapa.mjs](file:///C:/Users/Doug/.gemini/antigravity/brain/cf71a589-cd0b-4053-aeb9-fad30119e56b/scratch/Automato_Primo_v2/dist/mapa.mjs#L7-L30) e [fast.mjs](file:///C:/Users/Doug/.gemini/antigravity/brain/cf71a589-cd0b-4053-aeb9-fad30119e56b/scratch/Automato_Primo_v2/dist/fast.mjs))

- **Redução periódica por $48!$ em `mapCells(n)`:** Para $1 \le k \le 48$, vale $k! \mid 48!$. Logo, reduzindo $r = (N - 1) \bmod 48!$, o produto decrescente preserva $\prod_{j=0}^{k-2}(N - 1 - j) \equiv \prod_{j=0}^{k-2}(r - j) \pmod{k!}$. Dividindo exatamente por $(k - 1)!$, obtém-se $\binom{N-1}{k-1} \equiv \binom{r}{k-1} \pmod k$, e portanto:
  $$\binom{N}{k} \bmod N = \frac{N \cdot \left(\binom{r}{k-1} \bmod k\right)}{k}$$
  Notavelmente, quando $0 \le r < k - 1$, o fator $(r - j)$ atinge zero em $j = r$ antes de ficar negativo, zerando `previous` de forma exata. Validamos essa identidade contra cálculo direto em toda a vizinhança $N = 48! + [-5, +49]$.
- **Propriedade da primeira célula ativa:** Para qualquer composto $N \ge 4$ cujo menor fator primo é $p$, tem-se $\gcd(k!, N) = 1$ para $1 \le k < p$ (células zeradas) e, em $k = p$, $\binom{N-1}{p-1} \equiv (-1)^{p-1} \equiv 1 \pmod p$ (válido tanto para $p$ ímpar quanto para $p = 2$, pois $-1 \equiv 1 \pmod 2$), resultando exatamente em $\binom{N}{p} \bmod N = N/p$.
- **Modo rápido (`fastDecide`):** As 12 bases primo $[2, \dots, 37]$ decidem deterministicamente todo $N < 2^{64}$ pelo resultado de Sorenson & Webster (2017, $\psi_{12} > 3{,}18 \times 10^{23} > 2^{64}$). Acima de $2^{64}$, números de Mersenne $2^p - 1 < 2^{4096}$ recebem prova exata via Lucas–Lehmer, e demais entradas passam por 32 bases uniformes em $[2, N-2]$ geradas com *rejection sampling* sobre `crypto.getRandomValues` (erro por composto $\le 4^{-32} = 2^{-64}$).

---

## 3. Benchmarks Comparativos: Por que `reciprocos` vence `sinais` e `aks`

Os tempos abaixo foram medidos em Node v24.22.1 chamando `decide(N, method)` diretamente em primos onde `observeR8` é inconclusivo:

| Primo $N$ | Bits | `aks` ($r$ / bases / tempo) | `sinais` ($r$ / bases / tempo) | `reciprocos` ($r$ / bases / tempo) | Ganho (`reciprocos` vs `aks`) |
| :--- | ---: | :--- | :--- | :--- | ---: |
| $101$ | 7 | $r=53$ / $50$ / $7{,}4\text{ ms}$ | $r=106$ / $0^*$ / $0{,}2\text{ ms}$ | $r=53$ / $25$ / $3{,}9\text{ ms}$ | **1,90×** |
| $1.009$ | 10 | $r=107$ / $102$ / $45{,}4\text{ ms}$ | $r=214$ / $51$ / $41{,}4\text{ ms}$ | $r=107$ / $51$ / $23{,}6\text{ ms}$ | **1,92×** |
| $10.007$ | 14 | $r=229$ / $211$ / $310{,}6\text{ ms}$ | $r=458$ / $106$ / $302{,}9\text{ ms}$ | $r=229$ / $106$ / $157{,}4\text{ ms}$ | **1,97×** |
| $65.537$ | 17 | $r=311$ / $299$ / $1.451{,}3\text{ ms}$ | $r=622$ / $150$ / $1.456{,}9\text{ ms}$ | $r=311$ / $150$ / $729{,}2\text{ ms}$ | **1,99×** |

*\*Em $N = 101$, `sinais` encontra $r = 106 \ge N$ e encerra na exaustão de divisores.*

> [!NOTE]
> **Interpretação assintótica importante:** Como o menor módulo com $\operatorname{ord}_r(N) > L^2$ quase sempre é um primo ímpar $q$, forçar $r$ par no método `sinais` tipicamente leva a $r_{\text{sinais}} = 2q$. Isso corta o número de bases pela metade ($\lceil \ell/2 \rceil$), **mas dobra a dimensão do anel cíclico**, anulando quase todo o ganho em $N$ maiores. Já `reciprocos` mantém o anel mínimo $r = q$ **e** corta o número de bases pela metade, entregando um ganho real e consistente de **$\approx 2\times$**, além de capturar compostos rapidamente via Fermat escalar ($0{,}19\text{ ms}$ vs $9{,}17\text{ ms}$ em $1009 \times 1013$) e colisão recíproca ($5{,}74\text{ ms}$ vs $109{,}3\text{ ms}$ em $663.805.468.801$).

---

## 4. Achados de Código, UX e Oportunidades de Melhoria

Nenhum defeito compromete a correção matemática dos vereditos. Os pontos abaixo são melhorias de engenharia, desempenho e consistência:

1. **Recriação de `Web Worker` a cada execução e sobrescrita de `elapsed` ([app.mjs](file:///C:/Users/Doug/.gemini/antigravity/brain/cf71a589-cd0b-4053-aeb9-fad30119e56b/scratch/Automato_Primo_v2/dist/app.mjs#L236-L249)):**
   - A cada clique em "Executar teste" (ou nos botões de exemplo), `start()` instancia um `new Worker(...)` do zero, carrega os 4 módulos ES, recalcula $48!$, sobrescreve `result.elapsed` (que já havia sido medido com precisão dentro de [worker.mjs](file:///C:/Users/Doug/.gemini/antigravity/brain/cf71a589-cd0b-4053-aeb9-fad30119e56b/scratch/Automato_Primo_v2/dist/worker.mjs#L39)) com o tempo total desde o clique na thread principal e em seguida chama `terminate()`.
   - **Impacto:** Testes que levam $< 0{,}1\text{ ms}$ de matemática exibem o *overhead* de criação da thread ($10\text{–}40\text{ ms}$), tornando o ramo `if (ms < 0.1) return '< 0,1 ms'` em `duration()` ([app.mjs](file:///C:/Users/Doug/.gemini/antigravity/brain/cf71a589-cd0b-4053-aeb9-fad30119e56b/scratch/Automato_Primo_v2/dist/app.mjs#L30)) praticamente inalcançável. Reutilizar um único Worker ocioso (chamando `terminate()` apenas em cancelamento ou falha) deixaria a UI instantânea e o cronômetro fiel ao cálculo.

2. **Inconsistência de tipo em `result.factor` (`BigInt` vs `string`):**
   - Em [engine.mjs](file:///C:/Users/Doug/.gemini/antigravity/brain/cf71a589-cd0b-4053-aeb9-fad30119e56b/scratch/Automato_Primo_v2/dist/engine.mjs#L234) e [worker.mjs](file:///C:/Users/Doug/.gemini/antigravity/brain/cf71a589-cd0b-4053-aeb9-fad30119e56b/scratch/Automato_Primo_v2/dist/worker.mjs#L26), `factor` é `string`. Já em [fast.mjs](file:///C:/Users/Doug/.gemini/antigravity/brain/cf71a589-cd0b-4053-aeb9-fad30119e56b/scratch/Automato_Primo_v2/dist/fast.mjs#L44) (linhas 44 e 66), `factor` é retornado como `BigInt`. Hoje funciona porque `postMessage` usa *Structured Clone* e a UI converte com `BigInt(...)`, mas qualquer serialização futura (ex.: persistir histórico em `localStorage` via `JSON.stringify`) lançará `TypeError`. Padronizar `String(factor)` em `fast.mjs` elimina o risco.

3. **Atalho para números pares na API direta de `decide()` ([engine.mjs](file:///C:/Users/Doug/.gemini/antigravity/brain/cf71a589-cd0b-4053-aeb9-fad30119e56b/scratch/Automato_Primo_v2/dist/engine.mjs#L236-L241)):**
   - O filtro `if (evenRing && n % 2n === 0n)` só roda no método `sinais`. Na UI isso não afeta o usuário porque [worker.mjs](file:///C:/Users/Doug/.gemini/antigravity/brain/cf71a589-cd0b-4053-aeb9-fad30119e56b/scratch/Automato_Primo_v2/dist/worker.mjs#L25) intercepta pares antes, mas quem consumir `decide(n, 'aks')` ou `decide(n, 'reciprocos')` diretamente como biblioteca para um par grande (ex.: $2^{1000} + 2$) executará `perfectPower` e toda a busca de `chooseModulus` antes de testar $a = 2$. Basta remover `evenRing &&` na linha 237.

4. **Assimetria de método exibido no "Teste rápido" em $2^{64}$ ([worker.mjs](file:///C:/Users/Doug/.gemini/antigravity/brain/cf71a589-cd0b-4053-aeb9-fad30119e56b/scratch/Automato_Primo_v2/dist/worker.mjs#L27-L35)):**
   - Para $N < 2^{64}$ ímpar no modo `rapido` (como o padrão $N = 35$), o Worker roda `observeR8(n)` **antes** de `fastDecide(n)`, rotulando o método aplicado como `"Observador r = 8"`. Já para $N \ge 2^{64}$ no modo `rapido`, `observeR8(n)` é pulado e divisores pequenos caem em `"Verificação direta"`. A escolha faz sentido didático (exibir o observador logo na abertura em $N = 35$), mas vale ter ciência dessa transição de comportamento em $2^{64}$.

5. **Otimizações opcionais de performance para `engine.mjs`:**
   - **Via rápida IEEE-754 em `squareCyclic`:** Assim como `validOrder` já usa `Number` quando $r \le 94.906.265$ ([engine.mjs](file:///C:/Users/Doug/.gemini/antigravity/brain/cf71a589-cd0b-4053-aeb9-fad30119e56b/scratch/Automato_Primo_v2/dist/engine.mjs#L115)), quando $r(N - 1)^2 < 2^{53}$ (entradas até $\approx 21$ bits), uma convolução simétrica em `Float64Array` reduz o tempo de `squareCyclic` quase pela metade ($94{,}5\text{ ms}$ vs $175{,}3\text{ ms}$ em $N = 65.537$).
   - **MDC em lote em `reciprocalPlan`:** Acumular o produto $\prod_j (a \cdot b_j - 1) \bmod N$ a cada base $a$ e tirar um único `gcd(prod, n)` por iteração externa reduz o número de chamadas ao algoritmo de Euclides de $O(\ell^2)$ para $O(\ell)$ (fazendo busca individual apenas se `gcd > 1`).
   - **Progresso intra-base em `witness`:** Para entradas maiores no modo laboratório, emitir progresso a cada 16 ou 32 bits dentro de `witness` (similar ao que `fast.mjs` faz para $\ge 1024$ bits) evitaria que o contador de etapas pareça congelado durante a primeira congruência polinomial.

6. **Pequenos detalhes de UI / limpeza residual:**
   - Clicar nos exemplos (`1.009`, `162.401`) ou em `#switch-fast` preenche o `<input>` sem separador de milhar (`1009`), enquanto clicar no histórico preenche formatado (`formatN(result.n)` $\to$ `1.009`).
   - Há duas referências órfãs inofensivas de versões anteriores: o seletor `#help-secondary` em [app.mjs](file:///C:/Users/Doug/.gemini/antigravity/brain/cf71a589-cd0b-4053-aeb9-fad30119e56b/scratch/Automato_Primo_v2/dist/app.mjs#L291) e a regra `.presets button[aria-pressed=true]` em [style.css](file:///C:/Users/Doug/.gemini/antigravity/brain/cf71a589-cd0b-4053-aeb9-fad30119e56b/scratch/Automato_Primo_v2/dist/style.css#L5).
   - No modal "Como funciona" ([index.html](file:///C:/Users/Doug/.gemini/antigravity/brain/cf71a589-cd0b-4053-aeb9-fad30119e56b/scratch/Automato_Primo_v2/dist/index.html#L67)), vale mencionar brevemente junto à explicação da primeira célula ativa que compostos cujo menor fator primo é $> 48$ (como $1.009 \times 1.013 = 1.022.117$) terão as 48 células visíveis iguais a zero porque sua primeira célula ativa está além do recorte exibido.
