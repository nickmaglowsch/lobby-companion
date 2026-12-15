// "Vale a resposta mais nova": com pedidos que podem voltar fora de ordem, só o último a começar mexe na tela.

/** Cria um contador de pedidos. Cada chamada começa um pedido e devolve `fresh()`: verdadeiro enquanto
 *  nenhum pedido mais novo começou. */
export function latest(): () => () => boolean {
  let n = 0;
  return () => {
    const mine = ++n;
    return () => mine === n;
  };
}
