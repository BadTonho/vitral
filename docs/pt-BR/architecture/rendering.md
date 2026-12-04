# Renderização

O `vitral-render` desenha uma `Scene` com `wgpu`, numa janela ou numa imagem em memória.

## Cenas

Uma `Scene` lista primitivas em ordem de pintura, em pixels lógicos: itens posteriores cobrem os anteriores.

- **Caixa:** um retângulo com fundo, um raio por canto e uma borda opcional desenhada por dentro da borda externa.
- **Sombra:** uma sombra suave para uma caixa, com deslocamento, distância de desfoque e expansão. Uma sombra *oca* fica de fora embaixo da própria caixa.
- **Fundo desfocado:** uma superfície translúcida: o que foi desenhado atrás de uma caixa, desfocado, com uma tinta por cima.
- **Traço:** uma linha por três pontos com pontas arredondadas, como a marca de um checkbox ou a ponta de uma seta.
- **Imagem:** parte de um `Bitmap` esticada sobre um retângulo, com cantos arredondados, filtragem `Linear` ou `Nearest` e tintagem opcional.
- **SVG** (feature opcional `svg`): um documento `Svg` rasterizado na escala física da janela via `resvg` e mantido em cache LRU na GPU.
- **Canvas:** um `CanvasDrawing` vetorial 2D (caminhos, gradientes, traços, transformações, recorte) rasterizado na escala física via `tiny-skia` e mantido no cache LRU.
- **Superfície:** uma `GpuSurface` da própria aplicação renderizada por um `GpuPainter` em uma `wgpu::Texture` offscreen antes da passada principal e composta em ordem de pintura com cantos arredondados, recorte, opacidade e superfícies translúcidas por cima.
- **Texto:** um `TextLayout` já modelado pelo `vitral-text`, uma posição e uma cor.

`push_clip` e `pop_clip` recortam o que é adicionado entre eles; recortes aninhados se intersectam. Itens totalmente transparentes ficam de fora. `push_opacity` e `push_offset` esmaecem e deslocam o que é adicionado entre eles; cada item esmaece por conta própria.

## Um único pipeline

Toda primitiva vira uma instância do mesmo pipeline: seis vértices cobrindo sua área, mais os dados que o fragment shader precisa. Tudo menos imagens divide chamadas de desenho, então a ordem de pintura é preservada sem esforço: o texto de um botão sempre fica por cima do fundo dele. As imagens dividem as instâncias em lotes que ligam a textura delas, na ordem de pintura, nunca reordenados.

- **Caixas** são campos de distância com sinal. A borda é suavizada em um pixel em qualquer tamanho e escala, os cantos são arcos circulares de verdade, e a borda desenhada é a faixa entre a borda externa e essa borda deslocada para dentro pela largura da borda.
- **Sombras** são caixas com desfoque gaussiano calculadas analiticamente com a função erro: exatas ao longo das bordas retas, muito próximas nos cantos e bem mais baratas do que desfocar em várias passadas.
- **Glifos** vêm de duas texturas de atlas: máscaras de cobertura para o texto comum, tingidas com a cor do texto, e imagens RGBA para glifos coloridos como emoji, desenhados como são.

A saída usa alfa pré-multiplicado. As janelas usam um formato de superfície não sRGB quando disponível, então as cores aparecem exatamente como foram definidas, como em outros toolkits desktop.

- **Traços** são a união de dois campos de distância em forma de cápsula numa só instância, então cores translúcidas não se misturam duas vezes na junção.

## Superfícies translúcidas

Um frame sem fundo desfocado é desenhado direto no alvo, em uma única passada. Quando há um, o frame é desenhado em uma textura própria: antes de cada superfície a passada para, e a parte do frame atrás dela, um pouco maior que a superfície, é reduzida (em até 8 vezes, para raios grandes) e desfocada com uma gaussiana, na horizontal e depois na vertical. A superfície então amostra essa cópia, com a sua tinta, e o desenho continua. Como cada desfoque lê o frame como está naquele momento, superfícies empilhadas enxergam as que estão embaixo. O frame pronto é copiado para o alvo. As texturas são reaproveitadas de um frame para outro, e o pipeline de desfoque é criado na primeira vez em que é necessário. O custo cresce com a área e o número de superfícies, e quase nada com o raio.

Uma sombra embaixo de uma superfície translúcida a escureceria, então ela é desenhada oca.

## Imagens

Cada `Bitmap` tem a própria textura com mipmaps, filtrada linearmente. As cores são pré-multiplicadas pelo alfa antes de as cópias menores serem feitas, então pixels transparentes não vazam nas bordas. Uma imagem maior do que a GPU aceita é reduzida à metade até caber. Texturas de imagens não desenhadas recentemente são descartadas quando passam de 128 MiB.

## Atlas de glifos

Os glifos são rasterizados na primeira vez em que são desenhados num tamanho e colocados linha por linha num atlas de 2048 × 2048 (um para máscaras, outro para cores). Quando um atlas enche, ele é esvaziado e o frame é montado de novo, então os glifos que aquele frame precisa são colocados do zero; os que não estão mais na tela simplesmente saem.

## Escala

As cenas estão em pixels lógicos e o renderizador multiplica pelo fator de escala da janela. O texto é modelado uma vez em pixels lógicos e rasterizado no tamanho físico, então fica nítido em 150% ou 200%.

## Alvos

- `Renderer::for_window` cria uma superfície para uma janela e a devolve como `WindowSurface`, redimensionada junto com a janela. Uma superfície perdida ou desatualizada é configurada de novo e aquele frame é pulado.
- `Renderer::headless` não precisa de janela e, sem GPU, usa um adaptador por software (WARP no Windows, lavapipe no Linux). `render_image` devolve os pixels, e é assim que os testes conferem o desenho.

## Renderização por software

A feature opcional `software-renderer` rasteriza a mesma cena pela CPU em um buffer RGBA com alfa pré-multiplicado. Ela reutiliza a rasterização de glifos, SVG e canvas. A CPU compõe os recortes, a opacidade, as sombras e o desfoque do fundo. A camada de janela apresenta os pixels de janelas opacas com `softbuffer`. Veja [Componentes avançados](../guide/advanced-components.md) para escolher o renderizador e consultar seus limites.

## Testes

O `vitral-render` confere os dados das instâncias sem GPU, valida os shaders com o `naga` e desenha cenas reais em imagens para conferir os pixels: cantos arredondados, bordas, recorte, escala, degradê da sombra, cor do texto, opacidade e desfoque. Sem adaptador, esses testes de desenho imprimem `SKIPPED`; com `VITRAL_REQUIRE_GPU` definida, eles falham, e a CI a define no Windows e no Linux.
