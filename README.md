# 🔍 Facebook Group Member Extractor

A Rust CLI tool that extracts members from a Facebook group and exports them to an Excel (`.xlsx`) file.

## Prerequisites

### 1. Google Chrome
Make sure Google Chrome is installed:
```bash
google-chrome --version
```

### 2. ChromeDriver
ChromeDriver must match your Chrome version. Install it:

```bash
# Check your Chrome version
google-chrome --version

# Download matching ChromeDriver from:
# https://googlechromelabs.github.io/chrome-for-testing/

# Or install via package manager (Ubuntu/Debian):
sudo apt install chromium-chromedriver
# fedora
sudo dnf install chromedriver

```

### 3. Rust
Install Rust if you haven't already:
```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

## Build

```bash
cargo build --release
```

The binary will be at `target/release/fb-group-scraper`.

## Usage

### 1. Start ChromeDriver
In a separate terminal:
```bash
chromedriver --port=9515
```

### 2. Run the scraper
```bash
# Basic usage
cargo run --release -- --group-url "https://www.facebook.com/groups/YOUR_GROUP_ID"

# Custom output file
cargo run --release -- --group-url "https://www.facebook.com/groups/YOUR_GROUP_ID" --output my_members.xlsx

# Custom ChromeDriver port
cargo run --release -- --group-url "https://www.facebook.com/groups/YOUR_GROUP_ID" --port 4444
```

### CLI Options
| Flag | Short | Description | Default |
|------|-------|-------------|---------|
| `--group-url` | `-g` | Facebook group URL | *required* |
| `--output` | `-o` | Output Excel file path | `members.xlsx` |
| `--port` | `-p` | ChromeDriver port | `9515` |

## How It Works

1. **Login**: Opens Chrome and logs into Facebook with your credentials (entered interactively, never stored)
2. **Navigate**: Goes to the group's member list page
3. **Extract**: Scrolls through the member list, extracting names and profile URLs as new members load
4. **Export**: Writes all extracted data to a styled `.xlsx` Excel file

## Two-Factor Authentication

If your account has 2FA enabled, the tool will detect this and pause. Complete the verification in the browser window, then press **Enter** in the terminal to continue.

## Output

The generated `.xlsx` file contains:
| Column | Description |
|--------|-------------|
| # | Row number |
| Full Name | The member's display name |
| Profile URL | Clickable link to their Facebook profile |

## ⚠️ Disclaimer

This tool is for **educational purposes** and for extracting data from groups you **own or administer**. Scraping Facebook may violate their Terms of Service. Use at your own risk.
