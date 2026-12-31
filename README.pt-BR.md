# Vitrale

Um otimizador de sistema de código aberto para Windows e Linux, escrito em Rust. Ele mostra o que mede, explica o que altera e permite desfazer.

[English](README.md) · [Español](README.es.md) · [简体中文](README.zh-CN.md)

> **Desenvolvimento inicial.** A linha de comando e o aplicativo de desktop funcionam no Windows 11. O Linux ainda não foi testado em máquinas reais. Consulte o [roteiro](ROADMAP.md).

## Instalação

- **Windows 10 ou 11**: baixe o [Vitrale-setup.exe](https://github.com/zizarps/vitrale/releases/latest/download/Vitrale-setup.exe) e abra-o. Não precisa de permissões de administrador.
- **Linux**: baixe o `.AppImage`, `.deb` ou `.rpm` da [versão mais recente](https://github.com/zizarps/vitrale/releases/latest).
- **Somente linha de comando**: os arquivos `portable` da mesma página não precisam de instalação.

O programa ainda não tem certificado do Windows, então um aviso pode aparecer. Escolha **Mais informações** e depois **Executar assim mesmo**.

O instalador do Windows e o AppImage se atualizam sozinhos. Você pode desativar isso nas configurações.

## O que já funciona

- **Informações do sistema**: sistema operacional, processador, memória, adaptadores gráficos, volumes e energia.
- **Monitoramento em tempo real**: processador por núcleo, memória, arquivo de paginação, carga da GPU e memória de vídeo, discos, rede, bateria e os processos que mais consomem recursos. A temperatura e o consumo de energia da NVIDIA são opcionais.
- **Processos**: lista, busca, ordenação e árvore de processos pai e filho.
- **Otimizações** para jogos, desempenho, bateria e privacidade. Cada uma mostra os valores exatos, salva os anteriores e os restaura.
- **Jogos**: otimizações que ficam ativas somente enquanto um jogo está em execução.
- **Limpeza** de arquivos temporários antigos, despejos de memória de falhas e caches.
- **Programas de inicialização** e aplicativos instalados.
- **Diagnósticos** baseados em medições.
- **Recursos compatíveis**: quais leituras esta máquina suporta, verificado ao realizá-las.
- **Linha de comando** com textos em inglês, espanhol e português do Brasil, além de `--json` para scripts.
- **Modo portátil**: todos os dados ficam junto do programa.

Uma leitura indisponível é exibida com o motivo, nunca como zero.

## Uso

```sh
vitrale info
vitrale status
vitrale monitor --interval 2000
vitrale processes --sort memory --limit 10
vitrale processes --tree
vitrale capabilities
vitrale diagnose
vitrale config show
vitrale config set language es
```

Os comandos que alteram algo mostram uma prévia até que você adicione `--yes`:

```sh
vitrale optimizations
vitrale apply --profile privacy
vitrale apply --profile privacy --yes
vitrale history
vitrale restore --all
vitrale clean
vitrale startup list
vitrale games add game.exe
vitrale games watch
```

A limpeza é a única ação que não pode ser desfeita. Ativar ou desativar um programa de inicialização, restaurar e editar jogos têm efeito imediato.

Adicione `--json` a qualquer comando. `vitrale help` lista todas as opções.

Para usar o **modo portátil**, crie um arquivo vazio chamado `portable.marker` junto do programa. Os dados passam a ser gravados em uma pasta `data` ao lado dele.

## Compilação

Você precisa do [Rust](https://rustup.rs) 1.95 ou mais recente.

```sh
cargo build --release
```

O programa fica em `target/release/vitrale`. O [guia de desenvolvimento](docs/DEVELOPMENT.md) explica como compilar no Windows sem o Visual Studio.

## O que ele nunca fará

Desativar o antivírus, o firewall ou as atualizações de segurança. "Liberar" RAM. Limpar o Registro. Remover serviços em massa. Aplicar ajustes sem fundamento técnico. Coletar telemetria.

## Documentação

- [Arquitetura](docs/ARCHITECTURE.md)
- [Compatibilidade](docs/COMPATIBILITY.md): o que foi testado e onde
- [Benchmarks](docs/BENCHMARKS.md)
- [Otimizações](docs/OPTIMIZATIONS.md): o que cada uma faz e qual é o custo
- [Modelo de segurança](docs/SECURITY_MODEL.md)
- [Integração do frontend](docs/FRONTEND_INTEGRATION.md)
- [Como contribuir](CONTRIBUTING.md)

## Licença

O código-fonte está licenciado sob a licença [MIT](LICENSE).

Os recursos de terceiros mantêm suas próprias licenças e não são cobertos pela MIT:

- Ícones: [Solar Icon Set](https://github.com/480-Design/Solar-Icon-Set), da 480 Design, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)
- Fontes: Inter e Sora, [SIL Open Font License 1.1](https://openfontlicense.org)
