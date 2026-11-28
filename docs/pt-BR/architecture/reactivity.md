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

## Como a view usa isso

```rust
text(move || format!("Cliques: {}", count.get()))
```

A função de view roda uma vez. Uma propriedade passada como closure vira um efeito que calcula o valor e o guarda naquele único elemento. Alterar `count` executa de novo só esse efeito, que atualiza o texto, marca o elemento para uma nova medição e pede um redesenho. Nada mais é reconstruído.

## Regras que deixam o comportamento previsível

- **Efeitos nunca disparam a si mesmos.** Alterar, dentro de um efeito, um sinal que o próprio efeito lê não agenda outra execução.
- **Mudanças feitas por outros efeitos não se perdem.** Se outro efeito alterar um sinal enquanto um efeito roda, esse efeito roda de novo assim que a execução atual termina.
- **Laços são interrompidos e reportados.** Efeitos que ficam disparando uns aos outros são interrompidos após 10.000 execuções numa mesma mudança. O erro vai para o hook definido com `set_error_hook` (a plataforma o repassa para `App::on_error`); sem hook, ele gera um panic, já que é um bug.
- **Um efeito que gera panic não corrompe o runtime.** O estado de rastreamento é restaurado quando o corpo do efeito é interrompido.
- **Um runtime por thread.** Os handles não são `Send`: o estado da interface vive na thread que roda o loop de eventos.
