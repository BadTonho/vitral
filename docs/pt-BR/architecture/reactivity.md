# Reatividade

O `vitral-reactive` mantém a interface sincronizada com o estado da aplicação sem executar de novo as funções de view nem comparar árvores.

## Sinais, efeitos e memos

- `signal(valor)` guarda um valor e devolve um `Signal<T>`, um handle pequeno e `Copy` que as closures podem capturar à vontade. `get` e `with` leem; `set` e `update` alteram.
- `effect(corpo)` executa `corpo` agora e de novo sempre que um sinal que ele leu mudar. As dependências são registradas a cada execução, então um efeito que deixa de ler um sinal deixa de depender dele.
- `memo(f)` guarda um valor calculado. Efeitos que leem um memo só rodam de novo quando o valor calculado muda de fato, e não a cada mudança das entradas.
- `batch(f)` segura os efeitos enquanto `f` altera vários sinais e depois executa cada efeito afetado uma única vez.
- `untrack(f)` e `get_untracked` leem sem criar dependência.

## Escopos

Todo sinal e todo efeito pertencem ao escopo que estava rodando quando foram criados. Descartar um escopo para seus efeitos, executa seus callbacks `on_cleanup` e remove seus sinais, inclusive os de escopos aninhados. Cada elemento ganha seu próprio escopo, e uma `ViewTree` descarta seu escopo raiz ao ser destruída, então fechar uma janela para tudo o que ela criou.

Um efeito também é dono do que cria enquanto roda: antes de cada nova execução, os efeitos e sinais criados na execução anterior são descartados. Por isso efeitos aninhados nunca se acumulam.

## Contexto

`provide_context(valor)` deixa um valor disponível para tudo o que for criado dentro do escopo em execução; `use_context::<T>()` encontra o mais próximo, procurando nos escopos ao redor do atual. Um valor fornecido de novo no mesmo escopo substitui o anterior, e um fornecido num escopo interno o encobre ali. A árvore fornece assim o tema, as preferências do sistema e a área de transferência, que é o que `use_theme`, `use_system_preferences` e `use_clipboard` leem. O contexto é encontrado durante a montagem, então leia-o na função de view e leve o que ela devolve para os handlers de eventos.

`current_scope()` devolve o escopo em execução, para rodar código depois com o mesmo dono e contexto.

## Como a view usa isso

```rust
text(move || format!("Cliques: {}", count.get()))
```

Propriedades de layout, estilo de texto, cursor, contorno e semântica também são reativas.

A função de view roda uma vez. Uma propriedade passada como closure vira um efeito que calcula o valor e o guarda naquele único elemento. Alterar `count` executa de novo só esse efeito, que atualiza o texto, marca o elemento para uma nova medição e pede um redesenho. Nada mais é reconstruído.

`dynamic` e `for_each` são efeitos que mudam os filhos de um elemento. Cada filho que montam ganha o seu próprio escopo, pertencente ao elemento e não ao efeito, então sobrevive quando o efeito roda de novo: o `for_each` mantém o escopo de uma linha enquanto a sua chave continua e o descarta, com tudo o que a linha criou, quando a linha é removida.

## Regras que deixam o comportamento previsível

- **Efeitos nunca disparam a si mesmos.** Alterar, dentro de um efeito, um sinal que o próprio efeito lê não agenda outra execução.
- **Mudanças feitas por outros efeitos não se perdem.** Se outro efeito alterar um sinal enquanto um efeito roda, esse efeito roda de novo assim que a execução atual termina.
- **Laços são interrompidos e reportados.** Efeitos que ficam disparando uns aos outros são interrompidos após 10.000 execuções numa mesma mudança. O erro vai para o hook definido com `set_error_hook` (a plataforma o repassa para `App::on_error`); sem hook, ele gera um panic, já que é um bug.
- **Um efeito que gera panic não corrompe o runtime.** O estado de rastreamento é restaurado quando o corpo do efeito é interrompido.
- **Um runtime por thread.** Os handles não são `Send`: o estado da interface vive na thread que roda o loop de eventos.
