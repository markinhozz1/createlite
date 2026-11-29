# Create Lite

Mod de cinética escrito do zero, no espírito do [Create](https://github.com/Creators-of-Create/Create), para o [Horizon](https://github.com/rdbtCVS/horizon): a reimplementação de Minecraft 26.3 em Rust. O mod é um pacote WebAssembly (`.hmod`). Não é um port do Create em Java, e não usa código de `create-sunrise`, `create-for-horizon`, `the-atlanta/create-port` nem do Sunrise.

O alvo da API é o commit `f1bb66f353cf67f2aa4665293fc75c8d91186fc7` do fork [rdbtCVS/horizon](https://github.com/rdbtCVS/horizon) (o nightly em que um módulo WASM de exemplo carregou no servidor dedicado). A org `horizon-rust` não publica o SDK assinado desse commit. O empacotador tem de ser o `cargo-horizon-mod` **desse** checkout: um de outro commit gera um módulo que o jogo recusa.

Licença deste projeto: MIT. Veja [LICENSE](LICENSE) e os créditos no [NOTICE](NOTICE).

## Estado (v4)

Funciona no servidor dedicado desse nightly:

- manivela, roda d'água, eixo, engrenagem pequena, engrenagem grande, caixa de engrenagens, prensa mecânica e depósito;
- receitas de prensagem com entrada vanilla: `minecraft:iron_ingot`, `minecraft:copper_ingot` e `minecraft:gold_ingot` viram `create_lite:iron_sheet`, `create_lite:copper_sheet` e `create_lite:golden_sheet`; `minecraft:sugar_cane` vira `minecraft:paper`, como em `data/create/recipe/pressing/sugar_cane.json` do Create `mc1.21.1-6.0.10`;
- stress no mesmo critério do Create: capacidade = Σ (SU por RPM × |RPM gerado|) das fontes; uso = Σ (SU por RPM × |RPM teórico|) dos consumidores; sobrecarga quando capacidade &lt; uso.

| Peça | Papel | Valor no Create 6.0.10 |
| --- | --- | --- |
| Manivela | fonte | 32 RPM por 10 ticks, 8 SU/RPM |
| Roda d'água | fonte | `clamp(fluxo, −1, 1) × 8` RPM, 32 SU/RPM |
| Prensa | consumo | 8 SU/RPM |
| Eixo e engrenagens | transmissão | 0 SU |

A rede quebra com dois sinais opostos (`Conflict`) ou acima de 256 RPM (`TooFast`; 256 ainda passa). Uma manivela a 32 RPM alimenta uma prensa (256 SU dos dois lados) e para com duas. A prensa olha o depósito dois blocos abaixo. O ciclo tem 240 ticks; na metade, uma unidade da pilha vira o resultado.

As regras puras estão em `crates/create-lite-kinetics` (sem o jogo). Os testes em `crates/create-lite-kinetics/tests/parity.rs` citam arquivo e linha do Create. O crate WASM em `mod/` só registra blocos, itens, o serializer de receita e o block entity `create_lite:machine`.

## Como compilar

Regras e o pacote, sem o jogo:

```bash
cargo test
cargo clippy --all-targets -- -D warnings
```

`cargo test` confere as regras e, se `dist/create_lite.hmod` existir, abre esse zip do jeito que o carregador abre (manifesto, SHA-512, cabeçalho WASM, exports `horizon_layout`, `horizon_in` e `horizon_hook`). O `.hmod` não vai no git: cada um gera o seu.

O pacote precisa do checkout do Horizon nesse commit e do Rust 1.99.1 (o `cargo horizon-mod build --wasm` instala o toolchain na primeira vez, se o `rustup` existir).

```bash
git clone https://github.com/rdbtCVS/horizon
cd horizon && git checkout f1bb66f353cf67f2aa4665293fc75c8d91186fc7
cd /caminho/do/create-lite
HORIZON_SRC=/caminho/do/horizon bash scripts/build-hmod.sh
```

O script instala o `cargo-horizon-mod` desse commit (`cargo install --path crates/cargo-horizon-mod --locked`), copia `mod/` para dentro da árvore do jogo (é assim que o empacotador acha `crates/horizon-mod-api` sem o SDK assinado) e escreve:

`dist/create_lite.hmod`

## Como instalar e testar no servidor dedicado

O servidor dedicado é o próprio cliente, sem janela. Na pasta do servidor (a que já tem os recursos preparados do Horizon):

1. Copie `dist/create_lite.hmod` para `horizon-mods/create_lite.hmod`. `scripts/rodar-teste.ps1 -ServerDir <pasta>` faz essa cópia. A pasta do servidor é um argumento; o script não tem caminho fixo.
2. Em `horizon-mods.txt`, na mesma pasta do servidor, uma linha:

   ```
   mod.create_lite:true
   ```

3. `eula.txt` precisa conter `eula=true`. Sem isso o dedicado não sobe.
4. `server.properties` é o arquivo vanilla que o Horizon lê na subida (porta, `online-mode`, MOTD, nome do mundo). Ajuste o que o teste precisar; o mod não lê esse arquivo.
5. Na pasta do servidor:

   ```
   horizon-client.exe --dedicated --nogui
   ```

No log, com o mod sozinho:

```
Horizon: wasm mods loaded (1)
create_lite: 200 server ticks
```

A segunda linha sai a cada 200 ticks de servidor. Se outro módulo WASM também estiver carregado, o número entre parênteses sobe.

Cenário que passou no dedicado, com `setblock`. Manivela olhando para oeste, eixo no eixo X, prensa a leste, depósito dois blocos abaixo da prensa:

```
/setblock ~ ~ ~ create_lite:hand_crank[facing=west]
/setblock ~1 ~ ~ create_lite:shaft[axis=x]
/setblock ~2 ~ ~ create_lite:mechanical_press[facing=east]
/setblock ~2 ~-2 ~ create_lite:depot
```

No block entity do depósito, `Item` = `minecraft:iron_ingot` e `Count` = 1 (são as chaves que a prensa lê). Com a rede girando, o NBT da manivela fica `Rpm: -32` e `Fault: 0`: o facing oeste inverte o sinal, como `convertToDirection`. O `InUse` da manivela desce até 0. A prensa anda (`PressTicks`) e o depósito recebe `create_lite:iron_sheet`. Cobre, ouro e cana-de-açúcar seguem as outras três receitas; a cana sai `minecraft:paper`.

Clicar na manivela (mão principal) gira por 10 ticks. A mão secundária pede o sentido inverso, porque `BlockClick` neste commit não diz se o jogador está agachado. Clicar na roda d'água alterna `FlowScore` entre 0, 1 e −1.

## Histórico

**v1.** O carregador aceitou o módulo, e o mundo não abriu. O JSON em `data/create_lite/recipe/` usava `"type": "create_lite:pressing"` sem o serializer registrado. O Horizon recusa o data pack inteiro: `unregistered recipe serializer create_lite:pressing`. Além disso o block entity não entrava no loop de tick (falta `block_entity_ticks` com `ticks = true`), as receitas pediam `create_lite:iron_ingot` em vez do lingote vanilla, e o `BlockPart` da manivela e da roda d'água não estava ligado ao bloco, então o clique não chegaria nelas.

**v2.** O serializer, o tick e os ids vanilla foram corrigidos, mas a carga passou a morrer antes do mundo: `create_lite::Machine is attached to create_lite:hand_crank twice, by create_lite and create_lite` (e o mesmo na roda d'água). `block_entity_part` já cobre os blocos do tipo. Depois do `register`, `expand_block_entity_parts` copia esse part para cada bloco, como `BlockPart`, com o mesmo `type_name`. Um `block_part` extra do mesmo `Machine` é o segundo anexo, e `insert_part` recusa a subida. O clique fica no `impl BlockPart for Machine`, publicado por essa cópia. Não se registra o mesmo tipo de novo.

**v3.** Sem recusa, 200 ticks, prensa de ferro, cobre, ouro e cana. A cana ainda saía `create_lite:paper`.

**v4.** A cana sai `minecraft:paper`. O item `create_lite:paper` saiu do registro e dos idiomas. É o estado descrito acima.

## Limitações e próximos passos

O teste do v4 foi no servidor dedicado. O clique no cliente (a janela, não o `setblock` do dedicado) ainda precisa de uma passada própria.

Correias, fluidos, contraptions e trens ficam de fora. No WASM deste commit não há API para o que eles precisam: correia com itens em movimento, vetor de fluxo de fluido (`FluidState.getFlow`; a roda daqui só guarda um inteiro), entidades de contraption que se montam e andam, e a malha de trilhos do trem. Enquanto o Horizon não expuser isso no guest WASM, o bloco não passa a existir no jogo só porque o crate de regras cresceu.

Cabe em seguida, ainda só com bloco e block entity: mais consumidores com o mesmo stress, água de verdade se a API entregar o vetor de fluxo, agachar na manivela se `BlockClick` passar a dizer isso, e um modelo com eixo fino no lugar do cubo de cor sólida.

## Créditos

O comportamento e os números vêm do Create `mc1.21.1-6.0.10`, licença MIT, da equipe do Create (simibubi e colaboradores): https://github.com/Creators-of-Create/Create

Nenhuma textura, modelo ou som do Create entrou neste repositório. Esses arquivos do Create são de todos os direitos reservados. Os PNGs em `mod/assets/create_lite/textures/` são quadrados de cor sólida feitos para este mod. Não há binário do Horizon aqui: o `.hmod` é gerado no passo de compilação.
