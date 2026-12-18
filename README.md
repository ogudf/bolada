# BOLADA

Uma bola de demolição, uma corrente elástica e ondas de inimigos.

**[Jogar no navegador](https://ogudf.github.io/bolada/)** · **[Baixar](https://github.com/ogudf/bolada/releases/latest)**

| Controle | Ação |
|---|---|
| WASD / setas | mover (corra em círculos para girar a bola) |
| segurar clique esquerdo / J | rodar a bola; solte para arremessar na direção do mouse |
| Espaço / Shift / clique direito | dash (invencível) |
| ESC / P | pausar |
| M | liga/desliga o som |
| F / F11 | tela cheia |

A bola só machuca quando está rápida (laranja ou amarela). A cada onda você escolhe uma melhoria,
e a cada 5 ondas vem um chefe.

## Gráficos

| Plataforma | Backends |
|---|---|
| Linux | Vulkan, OpenGL |
| Windows | DirectX 12, Vulkan, OpenGL |
| macOS | Metal |
| Navegador | WebGL2 |

O jogo escolhe sozinho. Para forçar um: `bolada --backend vulkan|gl|dx12|metal`.
O nome do backend em uso aparece no canto do menu.

## Compilar

    cargo run --release
    ./scripts/web.sh && python3 -m http.server -d dist    # versão web

No Linux são necessários os pacotes de desenvolvimento do ALSA.
Os binários de macOS não são assinados: rode `xattr -d com.apple.quarantine bolada` após extrair.

## Publicação

Para lançar uma versão,
aumente `version` no `Cargo.toml` e envie para a `main`: a release `vX.Y.Z` é criada, e o
workflow `build` testa, anexa os pacotes e publica o site. Publicar uma release à mão também funciona.
