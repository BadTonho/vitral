# Renderização

O `vitral-render` desenha uma `Scene` com `wgpu`, numa janela ou numa imagem em memória.

## Cenas

Uma `Scene` lista primitivas em ordem de pintura, em pixels lógicos: itens posteriores cobrem os anteriores.

- **Caixa:** um retângulo com fundo, um raio por canto e uma borda opcional desenhada por dentro da borda externa.
- **Sombra:** uma sombra suave para uma caixa, com deslocamento, distância de desfoque e expansão.
- **Texto:** um `TextLayout` já modelado pelo `vitral-text`, uma posição e uma cor.

`push_clip` e `pop_clip` recortam o que é adicionado entre eles; recortes aninhados se intersectam. Itens totalmente transparentes ficam de fora.

## Um único pipeline

Toda primitiva vira uma instância do mesmo pipeline: seis vértices cobrindo sua área, mais os dados que o fragment shader precisa. Caixas, sombras e glifos dividem uma chamada de desenho, então a ordem de pintura é preservada sem esforço: o texto de um botão sempre fica por cima do fundo dele.

- **Caixas** são campos de distância com sinal. A borda é suavizada em um pixel em qualquer tamanho e escala, os cantos são arcos circulares de verdade, e a borda desenhada é a faixa entre a borda externa e essa borda deslocada para dentro pela largura da borda.
- **Sombras** são caixas com desfoque gaussiano calculadas analiticamente com a função erro: exatas ao longo das bordas retas, muito próximas nos cantos e bem mais baratas do que desfocar em várias passadas.
- **Glifos** vêm de duas texturas de atlas: máscaras de cobertura para o texto comum, tingidas com a cor do texto, e imagens RGBA para glifos coloridos como emoji, desenhados como são.

A saída usa alfa pré-multiplicado. As janelas usam um formato de superfície não sRGB quando disponível, então as cores aparecem exatamente como foram definidas, como em outros toolkits desktop.

## Atlas de glifos

Os glifos são rasterizados na primeira vez em que são desenhados num tamanho e colocados linha por linha num atlas de 2048 × 2048 (um para máscaras, outro para cores). Quando um atlas enche, ele é esvaziado e o frame é montado de novo, então os glifos que aquele frame precisa são colocados do zero; os que não estão mais na tela simplesmente saem.

## Escala

As cenas estão em pixels lógicos e o renderizador multiplica pelo fator de escala da janela. O texto é modelado uma vez em pixels lógicos e rasterizado no tamanho físico, então fica nítido em 150% ou 200%.

## Alvos

- `Renderer::for_window` cria uma superfície para uma janela e a devolve como `WindowSurface`, redimensionada junto com a janela. Uma superfície perdida ou desatualizada é configurada de novo e aquele frame é pulado.
- `Renderer::headless` não precisa de janela e, sem GPU, usa um adaptador por software (WARP no Windows, lavapipe no Linux). `render_image` devolve os pixels, e é assim que os testes conferem o desenho.

## Testes

O `vitral-render` confere os dados das instâncias sem GPU, valida o shader com o `naga` e desenha cenas reais em imagens para conferir os pixels: cantos arredondados, bordas, recorte, escala, degradê da sombra e cor do texto. Sem adaptador, esses testes de desenho imprimem `SKIPPED`; com `VITRAL_REQUIRE_GPU` definida, eles falham, e a CI a define no Windows e no Linux.
