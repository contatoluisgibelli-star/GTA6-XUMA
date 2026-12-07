<h1 align="center">GTA6-XUMA</h1>

<p align="center">
  <b>Launcher moderno estilo Steam + Engine <code>larp-xuma</code> (NVIDIA & AMD) + Mod Menu In-Game (<code>F4</code>) + Multi-Conta Xbox</b>
</p>

<p align="center">
  <a href="https://github.com/contatoluisgibelli-star/GTA6-XUMA/releases/latest">
    <img src="https://img.shields.io/badge/Baixar-GTA6--XUMA%20v3.2.0-22C55E?style=for-the-badge&logo=windows&logoColor=white" alt="Baixar GTA6-XUMA para Windows" height="40">
  </a>
  <br><br>
  <a href="https://github.com/contatoluisgibelli-star/GTA6-XUMA/releases">
    <img src="https://img.shields.io/github/downloads/contatoluisgibelli-star/GTA6-XUMA/total?style=for-the-badge&label=Downloads&color=16A34A&logo=github" alt="Total de Downloads">
  </a>
  <a href="https://gta6-xuma.contato-luisgibelli.workers.dev/stats">
    <img src="https://img.shields.io/endpoint?url=https%3A%2F%2Fgta6-xuma.contato-luisgibelli.workers.dev%2Fbadge.json&style=for-the-badge" alt="Jogadores Online Agora">
  </a>
  <a href="https://github.com/contatoluisgibelli-star/GTA6-XUMA/releases/latest">
    <img src="https://img.shields.io/github/v/release/contatoluisgibelli-star/GTA6-XUMA?style=for-the-badge&label=Vers%C3%A3o&color=0EA5E9" alt="Última Versão">
  </a>
  <a href="https://github.com/contatoluisgibelli-star/GTA6-XUMA/stargazers">
    <img src="https://img.shields.io/github/stars/contatoluisgibelli-star/GTA6-XUMA?style=for-the-badge&label=Stars&color=F59E0B" alt="GitHub Stars">
  </a>
  <a href="https://www.paypal.com/donate/?business=8KRDQ744ZBJPE&no_recurring=0&currency_code=BRL">
    <img src="https://img.shields.io/badge/Apoiar-PayPal-00457C?style=for-the-badge&logo=paypal&logoColor=white" alt="Apoiar o GTA6-XUMA via PayPal">
  </a>
</p>

> **Aviso importante:** Este repositório **não contém nem baixa nenhum arquivo do jogo** (`game_scarlett_master.exe`, arquivos `.rpf` ou assets proprietários). Cada usuário deve apontar o launcher para a própria cópia local.

---

## Capturas de Tela

<p align="center">
  <img src="docs/screenshots/dashboard.png" alt="Tela Principal do GTA6-XUMA v3.0.0" width="840">
  <br>
  <sub><b>Tela Principal:</b> detecção automática de hardware (NVIDIA e AMD), perfil recomendado, controles, idioma e Warm-Up em 2º plano</sub>
</p>

<table align="center">
  <tr>
    <td align="center">
      <img src="docs/screenshots/config.png" alt="Configurações do GTA6-XUMA" width="410">
      <br>
      <sub><b>Configurações:</b> Shader Heap NVIDIA (2048 MB), Motor Upstream (AMD/NVIDIA), Mod Menu F4 e Auto-Update</sub>
    </td>
    <td align="center">
      <img src="docs/screenshots/saves.png" alt="Gerenciador de Save Games Multi-Conta" width="410">
      <br>
      <sub><b>Gerenciador de Saves:</b> lista todas as contas Xbox, backups individuais em .zip e abertura direta da pasta de cada conta</sub>
    </td>
  </tr>
</table>

---

## Principais Recursos (v3.0.0)

### 1. Engine `larp-xuma` (base `larp 1.2.3` + Suporte Automático NVIDIA & AMD)
- **Redução massiva de RAM e VRAM**: consome ~9–10 GB de RAM Commit e ~1,6–6,6 GB de VRAM (ideal para placas de 8 GB como RTX 4060 / 4060 Ti e RX 6600/7600).
- **Detecção automática NVIDIA vs AMD**:
  - **NVIDIA GeForce (RTX 20/30/40/50)**: configura DLSS, Reflex, Frame Generation (`ngx` em 8 GB / `streamline` em 12 GB+), `--stream-budget 2000` e alerta/correção nativa de **Shader Heap NVIDIA (`2048 MB`)** direto no Launcher.
  - **AMD Radeon (RX 6000/7000/9000)**: configura automaticamente FSR Upscaler + FSR Frame Generation, `LARP_HEAP_FIRST_LANE=1`, `LARP_COMPILER_GUARD=1`, `LARP_ANTILAG2=1` e suporte ao motor `larp-amd`.
- **Sincronização Upstream (`⬇ MOTOR UPSTREAM`)**: busca automaticamente a última versão compatível do `larp` (NVIDIA) ou `larp-amd` (AMD) com backup automático antes de atualizar.
- **Warm-Up Silencioso em 2º Plano**: pré-compila os shaders mostrando progresso real (`0% → 100%`) no Launcher sem precisar abrir a janela do jogo.

### 2. XUMA Mod Menu In-Game (`[F4]` ou `RB + D-Pad Esquerda`) — 6 Abas via RAGE Native Invoker Real
- **Jogador**: Modo Deus (Invencível), Curar + Stamina 100%, Nunca Procurado (`0★`), Limpar Polícia, Veículo Indestrutível + Reparar 100%, Primeira Pessoa, Câmera Livre e 3 Slots de Posição.
- **Veículos (329 modelos em 25 categorias)**: Super, Esportivos, Clássicos, Muscle, SUVs, Motos, Helicópteros, Aviões, Barcos, Polícia/Emergência e mais — com scroll suave e troca rápida de categoria (`← / →`).
- **Armas (Pacotes + 106 armas em 10 categorias)**: LoadOut Completo, Equip, MELEE, Munição Infinita, Recarregar e todas as 106 armas separadas por categoria.
- **Skins / Peds**: Spawnar Clone/Companheiro, Teleportar até o Parceiro (Jason/Lucia) e Remover Peds Spawnados.
- **Teleporte**: **Ponto Marcado no Mapa (Waypoint — controle e mouse)** nativo sem voltar atrás + Subir/Descer + 3 Slots.
- **Mundo**: Hora do Dia, Congelar Relógio, Clima (7 opções), Slow-Mo, Gravidade e Polícia (`3★ / 5★ / 0★`).

### 3. Multi-Conta Xbox & Gerenciador de Saves
- **Seletor de Conta Nativo (`[Y]` na tela inicial e no topo do Launcher)**: suporta até 16 contas/perfis locais com saves totalmente isolados (`saves/<XUID>/`) e importação automática da Gamertag do Windows Xbox App.
- **Gerenciador de Save Games**: lista todas as contas existentes com contagem e tamanho dos arquivos, abre a pasta exata do save selecionado, cria backups com 1 clique e importa/exporta `.zip`.

### 4. Atalhos Dentro do Jogo
| Tecla | Função |
| :--- | :--- |
| **`F1`** | Menu de Configurações completo (tema moderno GTA6-XUMA em tela cheia) |
| **`F2`** | Pular espera inicial de pipelines e jogar enquanto compila em 2º plano |
| **`F3`** | Overlay de Telemetria (FPS, Frametime, RAM, VRAM, GPU Busy) |
| **`F4`** | **XUMA Mod Menu** (Modo Deus, Teleporte para Waypoint, Câmera) |

---

## Como Usar

1. Baixe o arquivo `GTA6-XUMA-v3.0.0.zip` na [última Release](https://github.com/contatoluisgibelli-star/GTA6-XUMA/releases/latest) e extraia em uma pasta.
2. Execute **`GTA6-XUMA.exe`** (não precisa de `.bat` nem terminal).
3. Aponte para a pasta onde está o seu `game_scarlett_master.exe`.
4. (NVIDIA) Se o Launcher avisar sobre **Shader Heap**, clique em **Corrigir (2048 MB)** e reinicie o PC uma vez para eliminar erros `0x887A0005`.
5. Clique em **JOGAR** (ou faça o **Warm-Up** em 2º plano antes para evitar engasgos iniciais).

---

## Estrutura & Licenças

| Pasta | Descrição | Licença |
| :--- | :--- | :--- |
| `launcher/` | Launcher WPF (`GTA6-XUMA.exe`), script de build e empacotador de Releases | **MIT** |
| `larp-xuma/` | Engine baseada em `larp 1.2.3` com tema GTA6-XUMA, Mod Menu `F4`, Multi-Conta Xbox e Warm-Up Headless | **GPL-3.0** |
| `presence-worker/` | Cloudflare Worker gratuito para o contador ao vivo ("Online / Jogando Agora") | **MIT** |

---

## Como Compilar Localmente

### Launcher (`GTA6-XUMA.exe`)
Requer apenas Windows 10/11 (.NET Framework 4.8 embutido):
```powershell
powershell -ExecutionPolicy Bypass -File launcher\build_launcher.ps1
```

### Engine (`xuma-runtime.exe`)
Requer Rust (toolchain nightly/stable recente) e DXC 1.8 (`$env:DXC`):
```powershell
cargo build --manifest-path larp-xuma\Cargo.toml --release -p larp
```
