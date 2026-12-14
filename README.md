<p align="center">
  <img src="docs/logo-corote.png" alt="GTA6-XUMA · Corote Edition" width="170">
</p>

<h1 align="center">GTA6-XUMA · Corote Edition (v4.0.0)</h1>

<p align="center">
  <b>Gerenciador & Compilador Open-Source de Ports GTA VI · Ranking PortWatch #1+ · Mod Menu Vice City (<code>F4</code>) · VISF PT-BR (<code>+18</code>) · Saves Unificados & Multi-Conta Xbox</b>
</p>

<p align="center">
  <a href="https://github.com/contatoluisgibelli-star/GTA6-XUMA/releases/latest">
    <img src="https://img.shields.io/badge/Baixar-GTA6--XUMA%20v4.0.0%20Corote%20Edition-06B6D4?style=for-the-badge&logo=windows&logoColor=white" alt="Baixar GTA6-XUMA v4.0.0 para Windows" height="42">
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
  <a href="https://www.buymeacoffee.com/xumabr">
    <img src="https://img.shields.io/badge/Buy%20Me%20a%20Coffee-xumabr-FFDD00?style=for-the-badge&logo=buy-me-a-coffee&logoColor=000000" alt="Buy me a coffee">
  </a>
</p>

> **Aviso importante:** O **GTA6-XUMA v4.0.0** **não embute ports pré-compilados, DLLs proprietárias nem nenhum arquivo do jogo** (`game_scarlett_master.exe` ou assets). Cada usuário aponta para a própria cópia local e escolhe quais ports open-source deseja compilar localmente (sem privilégios de administrador).

---

## Capturas de Tela (v4.0.0 · Corote Edition)

<p align="center">
  <img src="docs/screenshots/dashboard.jpg" alt="GTA6-XUMA v4.0.0 Corote Edition — Tela Principal" width="880">
  <br>
  <sub><b>Tela Principal Stage 9:</b> Catálogo PortWatch ordenado do #1 para baixo, versão oficial do repositório, switches diretos de <code>Mod Menu F4</code> e <code>VISF PT-BR (+18)</code>, avaliação conectada ao GitHub e interface 100% responsiva</sub>
</p>

<table align="center">
  <tr>
    <td align="center">
      <img src="docs/screenshots/pc-setup.jpg" alt="PC Setup & Check-in" width="430">
      <br>
      <sub><b>PC Setup & Check-in:</b> diagnóstico do PC, download automático sob demanda de D3D12, DLSS, FSR 3.1 e XeSS + reaproveitamento instantâneo de caches de shaders já compilados</sub>
    </td>
    <td align="center">
      <img src="docs/screenshots/saves.png" alt="Gerenciador de Saves Unificado" width="430">
      <br>
      <sub><b>Saves Unificados (<code>GTA6-XUMA\SAVES</code>):</b> leitura automática do nome da missão no arquivo <code>ASAV</code>, detecção de saves de outros ports em 1 clique e backups <code>.zip</code></sub>
    </td>
  </tr>
  <tr>
    <td align="center" colspan="2">
      <img src="docs/screenshots/modmenu-f4.jpg" alt="Mod Menu XUMA F4 estilo Vice City" width="640">
      <br>
      <sub><b>Mod Menu XUMA (<code>F4</code>):</b> novo visual translúcido estilo Vice City no canto superior esquerdo, aplicado automaticamente aos ports compatíveis compilados pelo launcher</sub>
    </td>
  </tr>
</table>

---

## Como Funciona o GTA6-XUMA v4.0.0 (Corote Edition)

### 1. Catálogo PortWatch #1+ & Compilação Local Rápida (Zero Ports Embutidos)
- **Ranking PortWatch em tempo real**: exibe automaticamente os ports open-source mais avançados do `#1` para baixo (**Vodka**, **LarpCity**, **MiniXS**, **Clancy**, etc.) com filtros rápidos (`Todos`, `NVIDIA`, `AMD`, `Instalados`) e botão **`+ Repo Git`** para apontar qualquer repositório Git (branch, tag ou commit).
- **Compilação local acelerada (`thin-LTO` + multi-core)**: compila em pasta isolada sem administrador, com barra de progresso contínua (`0% → 100%`), rollback para versão anterior e badge laranja de notificação quando sai atualização.
- **Configurações 100% isoladas por port**: cada port mantém seu próprio `settings.ini` sem que o launcher ou outro port sobrescreva suas preferências.

### 2. Mod Menu XUMA In-Game (`F4` ou `RB + D-Pad Esquerda`)
Injetado e compilado automaticamente em todos os ports compatíveis da família LARP / Vodka / MiniXS / Clancy:
- **Visual Vice City**: painel translúcido no canto superior esquerdo com 7 categorias organizadas (`Jogador`, `Veículos`, `Armas`, `Skins`, `Físico` com submenus expansíveis, `Teleporte` e `Mundo`).
- **Trava anti-crash**: troca de protagonista (`Jason / Lucia`) e teleporte até parceiro só liberam após a Lucia estar disponível na história (pós-prisão).
- **Toggle instantâneo**: ative ou desative diretamente pelo checkbox **`Mod Menu F4`** na tela inicial sem precisar recompilar.

### 3. VISF PT-BR (`+18`) com Auto-Patchers
- Checkbox dedicado com selo **`+18`** e aviso de confirmação de conteúdo adulto.
- Totalmente traduzido para **Português (BR)** (incluindo convite da Shirley Baker no WhatUp!) e executa automaticamente o **`Pester-UI-Patcher`** e **`Mandy-Areola-Patcher`** na pasta do jogo com backup `.bbc-orig`.

### 4. PC Setup & Check-in (Upscalers sob Demanda + Reaproveitamento de Cache)
- **Download e instalação automática em 1 clique** direto das fontes oficiais para **D3D12 Agility SDK**, **NVIDIA DLSS / Streamline Frame Gen**, **AMD FSR 3.1** e **Intel XeSS**.
- **Reaproveitamento instantâneo de cache de shaders**: detecta caches já compilados no PC (Vodka Standalone, LarpCity, Clancy, MiniXS e XUMA anterior) e reutiliza sem copiar arquivos nem esperar 20 minutos de recompilação.
- Verificação de **GPU/VRAM**, **RAM & Windows Pagefile** e **NVIDIA Shader Heap (2048 MB)**.

### 5. Saves Unificados (`GTA6-XUMA\SAVES`) & Seletor de Contas (`Y`)
- Todos os ports compartilham automaticamente os saves em **`GTA6-XUMA\SAVES`** (via junction NTFS sem admin), mantendo o `settings.ini` isolado por port.
- **Leitor de cabeçalho `ASAV`**: mostra o nome real da missão/save (ex.: `"(Salvamento automático) Preparativos"`), quantidade de slots e data.
- **Auto-detecção de saves externos**: encontra saves de outros ports no PC e importa com backup de segurança automático em 1 clique.
- **Seletor de Contas Nativo (`Y` na tela inicial do jogo)**: suporta múltiplas Gamertags locais com saves isolados por conta.

---

## Como Usar

1. Baixe **`GTA6-XUMA-v4.0.0-CoroteEdition.zip`** na [última Release](https://github.com/contatoluisgibelli-star/GTA6-XUMA/releases/latest) e extraia em uma pasta.
2. Execute **`GTA6-XUMA.exe`**.
3. No assistente inicial, confirme a pasta do seu `game_scarlett_master.exe` (detectada automaticamente).
4. Abra **`PC Setup & Check-in`** para conferir seu PC, baixar **D3D12 / DLSS / FSR / XeSS** em 1 clique (se necessário) e reaproveitar seu cache de shaders existente.
5. Escolha um port no **Catálogo PortWatch** (ou clique em **`+ Repo Git`**), compile uma vez e clique em **`▶ JOGAR`**!

---

## Apoie o Projeto

Se o **GTA6-XUMA** te ajudou, deixe uma **⭐ Star no GitHub** ou pague um café para fortalecer o desenvolvimento:

<p align="center">
  <a href="https://www.buymeacoffee.com/xumabr">
    <img src="https://img.shields.io/badge/Buy%20Me%20a%20Coffee-xumabr-FFDD00?style=for-the-badge&logo=buy-me-a-coffee&logoColor=000000" alt="Buy me a coffee" height="40">
  </a>
</p>

---

## Como Compilar o Launcher Localmente

Requer apenas Windows 10/11 (.NET Framework 4.8 embutido):
```powershell
powershell -ExecutionPolicy Bypass -File launcher\build_launcher.ps1
```
