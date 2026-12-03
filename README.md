# Pátio Vivo

**Um WMS com gêmeo digital 3D, feito em [Laravel for Rust](https://laravel.com/rust) + Inertia + React Three Fiber.**

Caminhões encostam de ré nas docas, empilhadeiras carregam e descarregam pela porta, separadores
percorrem os corredores coletando pedidos e as entregas de fornecedores são conferidas e guardadas
nas gôndolas: tudo ao vivo, numa cena 3D que qualquer número de pessoas pode acompanhar ao mesmo
tempo.

![O pátio ao vivo](docs/screenshots/patio.png)

> Projeto de estudo e demonstração do Laravel for Rust (beta). Não é um produto; os dados são
> gerados por um seeder.

[English summary below](#english-summary).

## O que ele faz

| | |
|---|---|
| ![Recebimento: descarga na doca](docs/screenshots/recebimento-descarga.png) | ![Recebimento: guarda nas gôndolas](docs/screenshots/recebimento-guarda.png) |
| **Recebimento.** A entrega chega, a empilhadeira descarrega pela porta da doca e os paletes ficam na área de conferência. | **Guarda.** Cada palete vai para o endereço sugerido por volumetria; o pino fica verde quando ele chega. |
| ![Pedido em separação](docs/screenshots/pedido.png) | ![Sala de controle](docs/screenshots/sala-de-controle.png) |
| **Pedidos.** Reserva FEFO, separação, embalagem, liberação e carregamento na doca. | **Sala de controle.** Simulação, comandos, gráficos ao vivo, log de atividade e espectadores. |
| ![Câmara fria por dentro](docs/screenshots/camara-fria.png) | ![Recebimento em inglês](docs/screenshots/receipt-en.png) |
| **Por dentro.** Clicar num armazém abre as gôndolas, com a ocupação de cada endereço. | **Em inglês.** Cada pessoa escolhe o idioma; as frases do servidor são traduzidas no navegador. |

- **Gêmeo digital 3D.** Três armazéns (seco, cross-dock e câmara fria), seis docas, gôndolas com
  ocupação por endereço, caminhões, empilhadeiras e separadores se movendo pela malha viária do
  pátio. Clicar num armazém abre o interior com as gôndolas; clicar em qualquer coisa mostra seus
  detalhes e acompanha com a câmera.
- **Pedidos de ponta a ponta.** Reserva por FEFO (primeiro a vencer, primeiro a sair), rota de
  separação, embalagem em caixas P/M/G, paletização, retenção opcional para liberação manual,
  agendamento de doca e expedição. O estoque e o razão de movimentações acompanham cada etapa.
- **Entrada de mercadoria.** O fornecedor anuncia a entrega e o sistema sugere um endereço por
  palete, pela volumetria e pelo peso, usando o mínimo de paletes. Se algum endereço comporta a
  linha inteira, vai para o melhor deles: primeiro um que já guarda o produto, depois a mesma
  coluna da gôndola, depois o mais perto da doca. Se nenhum comporta, vai para o mais espaçoso, e
  nunca se abre um palete pequeno só para completar um endereço. Refrigerados vão para a câmara
  fria. O caminhão descarrega na doca e um conferente conta os volumes; divergências ficam
  anotadas. Por fim a empilhadeira guarda palete por palete, e o estoque de cada endereço sobe no
  instante em que o palete é apoiado.
- **Coerência espacial.** O estado só aparece onde a ação acontece: "carregando" está na baia da
  doca e não no caminhão parado em outro lugar; os paletes descarregados estão na área de
  conferência atrás da porta.
- **Sala de controle.** Piloto automático que gera pedidos e entregas, ritmo da simulação,
  liberação manual, missões manuais, visitas de caminhão, avisos para todas as telas, além de
  pausar, retomar e cancelar missões. Pausar uma missão congela toda a cadeia que depende dela.
- **Tempo real.** A frota chega por SSE, num único quadro por segundo compartilhado por todas as
  conexões. A atividade, os avisos e a presença (quem está vendo o quê) chegam pelo Reverb
  (WebSocket).
- **Dois idiomas.** Toda frase existe em português e inglês e é traduzida no navegador de quem
  lê. O servidor guarda chaves com parâmetros, nunca texto pronto.

## Como funciona

**Missões guardam só o plano.** Cada missão é uma rota (polilinha + paradas com tempo de espera)
e um horário de partida. Posição, fase e progresso de um ator em qualquer instante são derivados do
plano e do relógio, no servidor e no navegador com o mesmo código. Por isso a cena roda fluida sem
receber posições: ela recebe planos, e só quando eles mudam. Pausa e cancelamento são colunas
(`paused_at`, `paused_ms`, `cancelled_at`) que entram nessa mesma conta.

**Rotas de verdade.** A malha do pátio (estradas, docas, corredores, cross-aisles) é um grafo no
PostGIS e as rotas saem do pgRouting. Caminhões só andam na estrada; empilhadeiras e separadores
entram nos corredores.

**Workflows duráveis.** `FulfillOrder` e `ReceiveGoods` são
[workflows](https://laravel.com/rust/docs/workflows) do Laravel for Rust. Cada etapa é um passo
gravado, e o run dorme até o momento em que o plano diz que a etapa termina. Se uma pausa empurrar
esse momento, ele dorme de novo. Um worker reiniciado continua exatamente de onde parou.

**Docas como recurso.** Uma visita reserva a doca. O caminhão só encosta quando a baia está livre,
e a empilhadeira só trabalha na porta enquanto ele está lá. O caminhão fica exatamente o tempo
dos paletes.

```
src/
├── actions/        um arquivo por domínio; cada função é um passo de workflow
│   ├── orders.rs       reservar, separar, embalar, reter, agendar doca, expedir
│   ├── receipts.rs     sugerir endereços, descarregar, conferir, guardar
│   ├── dock_operations.rs
│   └── missions.rs     planejar, agendar, pausar, cancelar
├── repositories/   SQL complexo (alocação FEFO, candidatos por volumetria, quadros das telas)
├── workflows/      FulfillOrder, ReceiveGoods
├── services/       Fleet: o quadro de 1 s compartilhado pelos streams
├── support/        geometria do site, movimento, embalagem, idioma
└── http/handlers/  handlers enxutos e orientados a recurso
resources/js/
├── components/waretrack/scene/    cena 3D (React Three Fiber)
├── components/waretrack/hud/      painéis sobre a cena
├── components/waretrack/control/  sala de controle
└── lib/waretrack/                 lógica pura, testada com vitest
lang/{pt_BR,en}/                   catálogo de frases
```

## Stack

- **Backend:** Laravel for Rust 0.1 (Rust 1.99), PostgreSQL 17 + PostGIS + pgRouting, filas e
  workflows no banco, Reverb.
- **Frontend:** Inertia 3, React, TypeScript, Tailwind 4, React Three Fiber + drei, Zustand,
  Vite+.

## Rodando localmente

### Requisitos

- Rust 1.99 (`rustup toolchain install 1.99`)
- Node 22
- Docker, para o Postgres com PostGIS e pgRouting

### 1. Framework

O app depende de um patch no `laravel-rust` que ainda não está publicado: o `migrate:fresh` tentava
apagar as views do PostGIS. Clone o framework ao lado do app e aplique o patch:

```bash
git clone https://github.com/laravel/rust-framework.git ../rust-framework
git -C ../rust-framework apply "$PWD/patches/laravel-rust-drop-extension-tables.patch"
```

O `Cargo.toml` já aponta para ele em `[patch.crates-io]`.

### 2. Banco

```bash
docker build -t patio-vivo-postgis docker/postgres
docker run -d --name patio-vivo-pg -p 5432:5432 \
  -e POSTGRES_PASSWORD=postgres -e POSTGRES_DB=laravel \
  patio-vivo-postgis
```

### 3. Aplicação

```bash
cp .env.example .env
# no .env: DB_HOST, DB_PORT, DB_DATABASE, DB_USERNAME, DB_PASSWORD
#          e BROADCAST_CONNECTION=reverb
cargo run -- key:generate
cargo run -- migrate:fresh --seed
npm install
npm run build
```

Em quatro terminais (`npm run dev` sobe os três primeiros juntos; o Reverb vai à parte):

```bash
cargo run                      # http://localhost:8000/waretrack
cargo run -- queue:work        # workflows de pedido e recebimento
npm run dev:vite
cargo run -- reverb:start      # atividade, avisos e presença
```

Para pôr o pátio em movimento, ligue o piloto automático na sala de controle
(`/waretrack/control`) ou rode:

```bash
cargo run -- missions:demo
cargo run -- orders:create
```

## Testes

```bash
BROADCAST_CONNECTION=discard cargo test   # testes de feature e de workflow (#[laravel::test])
npx vitest run                            # lógica de movimento, pátio e recebimento
cargo clippy --all-targets && npm run check
```

Os testes de workflow rodam pedidos e recebimentos inteiros avançando o relógio. Eles verificam
estoque, razão de movimentações, capacidade dos endereços, câmara fria e divergência de
conferência.

## English summary

**Pátio Vivo** ("living yard") is a warehouse management system with a live 3D digital twin, built
to explore [Laravel for Rust](https://laravel.com/rust). Trucks back into dock bays, forklifts
load and unload through the dock doors, pickers walk the aisles, and supplier deliveries are
unloaded, counted and put away slot by slot. A volumetric putaway suggestion takes volume and
weight into account. Everything is watched live by any number of viewers.

Missions store only their plan (route, stops, start time). Every position is derived from the plan
and the clock, on the server and in the browser alike. Routes come from pgRouting over a PostGIS
yard graph. Orders and receipts run as durable workflows that sleep until the plan says each stage
ends. The fleet streams over SSE as one shared frame per second, and activity and presence go over
Reverb. Every phrase exists in Portuguese and English. See the Portuguese sections above for setup;
the commands are the same.

## Licença

MIT. Construído sobre o esqueleto do Laravel for Rust, também MIT (veja `LICENSE.md`).
