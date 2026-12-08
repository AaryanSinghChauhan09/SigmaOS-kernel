// SigmaOS UART 16550 Serial Port Driver
// Inspired by Linux drivers/tty/serial/8250/
//
// Provides serial communication for kernel debug logging and console I/O.
// Supports COM1-COM4 with configurable baud rate, data format, and FIFO.

use std::fmt;

// ──────────────────────────── I/O Port Abstraction ────────────────────────────

/// Trait for abstracting port I/O operations.
/// On bare-metal, this uses `in`/`out` x86 instructions.
/// In hosted mode, this provides a simulation layer.
pub trait PortIo {
    fn read_port(&self, port: u16) -> u8;
    fn write_port(&self, port: u16, value: u8);
}

/// Emulated 16550 UART for hosted (std) environments and tests.
///
/// This is a functional register-file model, not a real device: it
/// implements enough 16550 semantics (DLAB divisor latches, LSR status,
/// loopback mode, RX FIFO) for [`SerialPort`] to run its full init and
/// I/O sequences against it. Bytes "transmitted" while not in loopback
/// mode are recorded in `tx_log` and can be inspected via
/// [`Self::take_transmit_log`]; bytes for reception can be injected via
/// [`Self::inject_received`].
#[derive(Debug)]
pub struct Emulated16550Io {
    /// Per-port register state keyed by port base (port & !0x7).
    /// RefCell because `PortIo::read_port` takes `&self` yet must pop the
    /// RX FIFO — serial I/O is single-threaded by design.
    ports: std::cell::RefCell<std::collections::HashMap<u16, EmulatedPort>>,
}

/// State for one emulated UART (8 consecutive I/O ports).
#[derive(Debug, Default)]
struct EmulatedPort {
    /// Shadow register file for offsets 0..8 (IER/IIR-FCR/LCR/MCR/SCR…)
    regs: [u8; 8],
    /// Receive FIFO — bytes available for the Data register read.
    rx_fifo: std::collections::VecDeque<u8>,
    /// Bytes written to the Data register while NOT in loopback mode.
    tx_log: std::collections::VecDeque<u8>,
}

impl Emulated16550Io {
    pub fn new() -> Self {
        Self {
            ports: std::cell::RefCell::new(std::collections::HashMap::new()),
        }
    }

    /// Inject bytes as if received from the serial line (test/simulation).
    pub fn inject_received(&mut self, port_base: u16, data: &[u8]) {
        let mut ports = self.ports.borrow_mut();
        let st = ports.entry(port_base).or_default();
        for &b in data {
            st.rx_fifo.push_back(b);
        }
    }

    /// Drain and return all bytes transmitted (non-loopback) on `port_base`.
    pub fn take_transmit_log(&mut self, port_base: u16) -> Vec<u8> {
        let mut ports = self.ports.borrow_mut();
        ports
            .entry(port_base)
            .or_default()
            .tx_log
            .drain(..)
            .collect()
    }
}

impl Default for Emulated16550Io {
    fn default() -> Self {
        Self::new()
    }
}

/// 16550 register index from an absolute port address. All standard COM
/// bases are 8-byte aligned, so `port & 7` selects the register.
fn reg_index(port: u16) -> usize {
    (port & 0x7) as usize
}

fn port_base(port: u16) -> u16 {
    port & !0x7
}

impl PortIo for Emulated16550Io {
    fn read_port(&self, port: u16) -> u8 {
        let mut ports = self.ports.borrow_mut();
        let st = ports.entry(port_base(port)).or_default();
        let idx = reg_index(port);
        let lcr = st.regs[UartRegister::LineControl.offset() as usize];
        match idx {
            // Data register: divisor latch when DLAB=1, else RX FIFO pop.
            x if x == UartRegister::Data.offset() as usize => {
                if lcr & lcr::DLAB != 0 {
                    st.regs[x]
                } else {
                    st.rx_fifo.pop_front().unwrap_or(0)
                }
            }
            // LSR is computed, not stored: TX always ready, RX reflects FIFO.
            x if x == UartRegister::LineStatus.offset() as usize => {
                let mut status = lsr::TX_HOLDING_EMPTY | lsr::TX_EMPTY;
                if !st.rx_fifo.is_empty() {
                    status |= lsr::DATA_READY;
                }
                status
            }
            _ => st.regs[idx],
        }
    }

    fn write_port(&self, port: u16, value: u8) {
        let mut ports = self.ports.borrow_mut();
        let st = ports.entry(port_base(port)).or_default();
        let idx = reg_index(port);
        let lcr = st.regs[UartRegister::LineControl.offset() as usize];
        let mcr = st.regs[UartRegister::ModemControl.offset() as usize];
        match idx {
            // Data register write: divisor latch low when DLAB=1,
            // loopback echo when MCR.LOOPBACK=1, else record as TX.
            x if x == UartRegister::Data.offset() as usize => {
                if lcr & lcr::DLAB != 0 {
                    st.regs[x] = value;
                } else if mcr & mcr::LOOPBACK != 0 {
                    st.rx_fifo.push_back(value);
                } else {
                    st.tx_log.push_back(value);
                }
            }
            _ => st.regs[idx] = value,
        }
    }
}

// ──────────────────────────── UART Register Definitions ───────────────────────

/// UART 16550 register offsets from base address
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u16)]
pub enum UartRegister {
    /// Data Register (read: RX buffer, write: TX buffer)
    /// When DLAB=1: Divisor Latch Low byte
    Data = 0,
    /// Interrupt Enable Register
    /// When DLAB=1: Divisor Latch High byte
    InterruptEnable = 1,
    /// Interrupt Identification Register (read)
    /// FIFO Control Register (write)
    IirFcr = 2,
    /// Line Control Register (data format, DLAB bit)
    LineControl = 3,
    /// Modem Control Register (DTR, RTS, loopback)
    ModemControl = 4,
    /// Line Status Register (data ready, TX empty, errors)
    LineStatus = 5,
    /// Modem Status Register (CTS, DSR, RI, DCD)
    ModemStatus = 6,
    /// Scratch Register
    Scratch = 7,
}

impl UartRegister {
    pub fn offset(self) -> u16 {
        self as u16
    }
}

/// Line Status Register bit flags
pub mod lsr {
    pub const DATA_READY: u8 = 0x01;
    pub const OVERRUN_ERROR: u8 = 0x02;
    pub const PARITY_ERROR: u8 = 0x04;
    pub const FRAMING_ERROR: u8 = 0x08;
    pub const BREAK_INDICATOR: u8 = 0x10;
    pub const TX_HOLDING_EMPTY: u8 = 0x20;
    pub const TX_EMPTY: u8 = 0x40;
    pub const FIFO_ERROR: u8 = 0x80;
}

/// Modem Control Register bit flags
pub mod mcr {
    pub const DTR: u8 = 0x01;
    pub const RTS: u8 = 0x02;
    pub const OUT1: u8 = 0x04;
    pub const OUT2: u8 = 0x08;
    pub const LOOPBACK: u8 = 0x10;
}

/// FIFO Control Register bit flags
pub mod fcr {
    pub const ENABLE_FIFO: u8 = 0x01;
    pub const CLEAR_RX: u8 = 0x02;
    pub const CLEAR_TX: u8 = 0x04;
    pub const DMA_MODE: u8 = 0x08;
    pub const TRIGGER_1: u8 = 0x00;
    pub const TRIGGER_4: u8 = 0x40;
    pub const TRIGGER_8: u8 = 0x80;
    pub const TRIGGER_14: u8 = 0xC0;
}

/// Interrupt Enable Register bit flags
pub mod ier {
    pub const RX_AVAILABLE: u8 = 0x01;
    pub const TX_EMPTY: u8 = 0x02;
    pub const LINE_STATUS: u8 = 0x04;
    pub const MODEM_STATUS: u8 = 0x08;
}

/// Line Control Register bit flags
pub mod lcr {
    pub const DLAB: u8 = 0x80;
    pub const BREAK_ENABLE: u8 = 0x40;
}

// ──────────────────────────── COM Port Definitions ────────────────────────────

/// Standard COM port base I/O addresses
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComPort {
    COM1 = 0x3F8,
    COM2 = 0x2F8,
    COM3 = 0x3E8,
    COM4 = 0x2E8,
}

impl ComPort {
    pub fn base_address(self) -> u16 {
        self as u16
    }

    pub fn irq(self) -> u8 {
        match self {
            ComPort::COM1 | ComPort::COM3 => 4,
            ComPort::COM2 | ComPort::COM4 => 3,
        }
    }
}

// ──────────────────────────── Serial Configuration ───────────────────────────

/// Baud rate divisor values for the 16550 UART (1.8432 MHz oscillator)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BaudRate {
    Baud115200 = 1,
    Baud57600 = 2,
    Baud38400 = 3,
    Baud19200 = 6,
    Baud9600 = 12,
    Baud4800 = 24,
    Baud2400 = 48,
    Baud1200 = 96,
}

impl BaudRate {
    pub fn divisor(self) -> u16 {
        self as u16
    }
}

/// Data bits per character
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataBits {
    Five = 0x00,
    Six = 0x01,
    Seven = 0x02,
    Eight = 0x03,
}

/// Stop bits
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopBits {
    One = 0x00,
    Two = 0x04,
}

/// Parity mode
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Parity {
    None = 0x00,
    Odd = 0x08,
    Even = 0x18,
    Mark = 0x28,
    Space = 0x38,
}

/// Serial port configuration
#[derive(Debug, Clone, Copy)]
pub struct SerialConfig {
    pub baud_rate: BaudRate,
    pub data_bits: DataBits,
    pub stop_bits: StopBits,
    pub parity: Parity,
}

impl Default for SerialConfig {
    fn default() -> Self {
        Self {
            baud_rate: BaudRate::Baud115200,
            data_bits: DataBits::Eight,
            stop_bits: StopBits::One,
            parity: Parity::None,
        }
    }
}

// ──────────────────────────── Serial Port Driver ─────────────────────────────

/// UART 16550 Serial Port Driver
///
/// Provides byte-level and string-level I/O over a standard PC serial port.
/// Initialization performs a loopback self-test to verify the UART is functional.
#[derive(Debug)]
pub struct SerialPort {
    /// COM port base address
    base: u16,
    /// COM port identifier
    port: ComPort,
    /// Configuration
    config: SerialConfig,
    /// Whether the port has been initialized
    initialized: bool,
    /// Bytes transmitted count
    tx_count: u64,
    /// Bytes received count
    rx_count: u64,
    /// Error count
    error_count: u64,
}

impl SerialPort {
    /// Create a new serial port driver for the given COM port
    pub fn new(port: ComPort) -> Self {
        Self {
            base: port.base_address(),
            port,
            config: SerialConfig::default(),
            initialized: false,
            tx_count: 0,
            rx_count: 0,
            error_count: 0,
        }
    }

    /// Create with custom configuration
    pub fn with_config(port: ComPort, config: SerialConfig) -> Self {
        Self {
            base: port.base_address(),
            port,
            config,
            initialized: false,
            tx_count: 0,
            rx_count: 0,
            error_count: 0,
        }
    }

    /// Initialize the UART with the configured settings
    ///
    /// Performs:
    /// 1. Disable all interrupts
    /// 2. Set DLAB to configure baud rate divisor
    /// 3. Configure data format (data bits, stop bits, parity)
    /// 4. Enable and clear FIFOs (14-byte trigger)
    /// 5. Configure modem control (DTR, RTS, OUT2)
    /// 6. Loopback self-test
    /// 7. Normal operation mode
    pub fn init(&mut self, io: &dyn PortIo) -> Result<(), SerialError> {
        // Step 1: Disable all interrupts
        io.write_port(self.reg(UartRegister::InterruptEnable), 0x00);

        // Step 2: Enable DLAB to set baud rate
        io.write_port(self.reg(UartRegister::LineControl), lcr::DLAB);

        // Set divisor (low byte then high byte)
        let divisor = self.config.baud_rate.divisor();
        io.write_port(self.reg(UartRegister::Data), (divisor & 0xFF) as u8);
        io.write_port(
            self.reg(UartRegister::InterruptEnable),
            ((divisor >> 8) & 0xFF) as u8,
        );

        // Step 3: Set data format (clears DLAB)
        let line_ctrl =
            self.config.data_bits as u8 | self.config.stop_bits as u8 | self.config.parity as u8;
        io.write_port(self.reg(UartRegister::LineControl), line_ctrl);

        // Step 4: Enable FIFO, clear buffers, 14-byte trigger threshold
        io.write_port(
            self.reg(UartRegister::IirFcr),
            fcr::ENABLE_FIFO | fcr::CLEAR_RX | fcr::CLEAR_TX | fcr::TRIGGER_14,
        );

        // Step 5: Set modem control (DTR + RTS + OUT2 for interrupts)
        io.write_port(
            self.reg(UartRegister::ModemControl),
            mcr::DTR | mcr::RTS | mcr::OUT2,
        );

        // Step 6: Loopback self-test
        io.write_port(
            self.reg(UartRegister::ModemControl),
            mcr::DTR | mcr::RTS | mcr::OUT1 | mcr::OUT2 | mcr::LOOPBACK,
        );

        // Send test byte
        let test_byte: u8 = 0xAE;
        io.write_port(self.reg(UartRegister::Data), test_byte);

        // Read back and verify
        let readback = io.read_port(self.reg(UartRegister::Data));
        if readback != test_byte {
            return Err(SerialError::LoopbackFailed {
                sent: test_byte,
                received: readback,
            });
        }

        // Step 7: Normal operation (disable loopback, enable IRQs on modem)
        io.write_port(
            self.reg(UartRegister::ModemControl),
            mcr::DTR | mcr::RTS | mcr::OUT1 | mcr::OUT2,
        );

        self.initialized = true;
        Ok(())
    }

    /// Write a single byte, waiting for TX holding register to be empty
    pub fn write_byte(&mut self, io: &dyn PortIo, byte: u8) {
        // Poll until the transmitter holding register is empty
        while io.read_port(self.reg(UartRegister::LineStatus)) & lsr::TX_HOLDING_EMPTY == 0 {
            core::hint::spin_loop();
        }
        io.write_port(self.reg(UartRegister::Data), byte);
        self.tx_count += 1;
    }

    /// Read a single byte, waiting for data to be available
    pub fn read_byte(&mut self, io: &dyn PortIo) -> u8 {
        while !self.data_available(io) {
            core::hint::spin_loop();
        }
        let byte = io.read_port(self.reg(UartRegister::Data));
        self.rx_count += 1;
        byte
    }

    /// Try to read a byte without blocking (returns None if no data)
    pub fn try_read_byte(&mut self, io: &dyn PortIo) -> Option<u8> {
        if self.data_available(io) {
            let byte = io.read_port(self.reg(UartRegister::Data));
            self.rx_count += 1;
            Some(byte)
        } else {
            None
        }
    }

    /// Write a string, converting newlines to CR+LF
    pub fn write_string(&mut self, io: &dyn PortIo, s: &str) {
        for byte in s.bytes() {
            if byte == b'\n' {
                self.write_byte(io, b'\r');
            }
            self.write_byte(io, byte);
        }
    }

    /// Check if data is available to read
    pub fn data_available(&self, io: &dyn PortIo) -> bool {
        io.read_port(self.reg(UartRegister::LineStatus)) & lsr::DATA_READY != 0
    }

    /// Check if transmitter can accept data
    pub fn can_transmit(&self, io: &dyn PortIo) -> bool {
        io.read_port(self.reg(UartRegister::LineStatus)) & lsr::TX_HOLDING_EMPTY != 0
    }

    /// Check for line errors
    pub fn check_errors(&self, io: &dyn PortIo) -> Option<LineError> {
        let status = io.read_port(self.reg(UartRegister::LineStatus));
        if status & (lsr::OVERRUN_ERROR | lsr::PARITY_ERROR | lsr::FRAMING_ERROR) != 0 {
            Some(LineError {
                overrun: status & lsr::OVERRUN_ERROR != 0,
                parity: status & lsr::PARITY_ERROR != 0,
                framing: status & lsr::FRAMING_ERROR != 0,
                break_detected: status & lsr::BREAK_INDICATOR != 0,
            })
        } else {
            None
        }
    }

    /// Enable specific interrupts
    pub fn enable_interrupts(&self, io: &dyn PortIo, mask: u8) {
        let current = io.read_port(self.reg(UartRegister::InterruptEnable));
        io.write_port(self.reg(UartRegister::InterruptEnable), current | mask);
    }

    /// Disable all interrupts
    pub fn disable_interrupts(&self, io: &dyn PortIo) {
        io.write_port(self.reg(UartRegister::InterruptEnable), 0x00);
    }

    /// Get the COM port identifier
    pub fn port(&self) -> ComPort {
        self.port
    }

    /// Get transmission statistics
    pub fn stats(&self) -> SerialStats {
        SerialStats {
            tx_count: self.tx_count,
            rx_count: self.rx_count,
            error_count: self.error_count,
            initialized: self.initialized,
            port: self.port,
        }
    }

    /// Calculate register address from base + offset
    fn reg(&self, register: UartRegister) -> u16 {
        self.base + register.offset()
    }
}

// ──────────────────────────── Serial Logger ──────────────────────────────────

/// Kernel log levels (matching Linux's printk levels)
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LogLevel {
    Emergency = 0,
    Alert = 1,
    Critical = 2,
    Error = 3,
    Warning = 4,
    Notice = 5,
    Info = 6,
    Debug = 7,
}

impl LogLevel {
    pub fn prefix(self) -> &'static str {
        match self {
            LogLevel::Emergency => "[EMERG]",
            LogLevel::Alert => "[ALERT]",
            LogLevel::Critical => "[CRIT] ",
            LogLevel::Error => "[ERROR]",
            LogLevel::Warning => "[WARN] ",
            LogLevel::Notice => "[NOTE] ",
            LogLevel::Info => "[INFO] ",
            LogLevel::Debug => "[DEBUG]",
        }
    }
}

impl fmt::Display for LogLevel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.prefix())
    }
}

/// High-level serial logging interface
///
/// Wraps a `SerialPort` to provide structured kernel log output
/// with log levels, timestamps, and formatted messages.
pub struct SerialLogger {
    port: SerialPort,
    min_level: LogLevel,
    message_count: u64,
}

impl SerialLogger {
    /// Create a new logger on the given COM port
    pub fn new(com_port: ComPort) -> Self {
        Self {
            port: SerialPort::new(com_port),
            min_level: LogLevel::Debug,
            message_count: 0,
        }
    }

    /// Initialize the underlying serial port
    pub fn init(&mut self, io: &dyn PortIo) -> Result<(), SerialError> {
        self.port.init(io)?;
        self.log(io, LogLevel::Info, "SigmaOS serial logger initialized");
        Ok(())
    }

    /// Set minimum log level (messages below this level are discarded)
    pub fn set_min_level(&mut self, level: LogLevel) {
        self.min_level = level;
    }

    /// Log a message at the given level
    pub fn log(&mut self, io: &dyn PortIo, level: LogLevel, message: &str) {
        if level > self.min_level {
            return;
        }
        self.message_count += 1;
        let prefix = level.prefix();
        self.port.write_string(io, prefix);
        self.port.write_string(io, " ");
        self.port.write_string(io, message);
        self.port.write_string(io, "\n");
    }

    /// Log at Emergency level
    pub fn emergency(&mut self, io: &dyn PortIo, msg: &str) {
        self.log(io, LogLevel::Emergency, msg);
    }

    /// Log at Error level
    pub fn error(&mut self, io: &dyn PortIo, msg: &str) {
        self.log(io, LogLevel::Error, msg);
    }

    /// Log at Warning level
    pub fn warn(&mut self, io: &dyn PortIo, msg: &str) {
        self.log(io, LogLevel::Warning, msg);
    }

    /// Log at Info level
    pub fn info(&mut self, io: &dyn PortIo, msg: &str) {
        self.log(io, LogLevel::Info, msg);
    }

    /// Log at Debug level
    pub fn debug(&mut self, io: &dyn PortIo, msg: &str) {
        self.log(io, LogLevel::Debug, msg);
    }

    /// Get message count
    pub fn message_count(&self) -> u64 {
        self.message_count
    }
}

// ──────────────────────────── Error Types ─────────────────────────────────────

/// Serial port error types
#[derive(Debug, Clone)]
pub enum SerialError {
    /// Loopback test failed during initialization
    LoopbackFailed { sent: u8, received: u8 },
    /// Port not initialized
    NotInitialized,
    /// Timeout waiting for data
    Timeout,
    /// Line error detected
    LineError(LineError),
}

impl fmt::Display for SerialError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SerialError::LoopbackFailed { sent, received } => {
                write!(
                    f,
                    "UART loopback test failed: sent 0x{:02X}, received 0x{:02X}",
                    sent, received
                )
            }
            SerialError::NotInitialized => write!(f, "Serial port not initialized"),
            SerialError::Timeout => write!(f, "Serial I/O timeout"),
            SerialError::LineError(e) => write!(f, "Line error: {}", e),
        }
    }
}

/// Line status error details
#[derive(Debug, Clone)]
pub struct LineError {
    pub overrun: bool,
    pub parity: bool,
    pub framing: bool,
    pub break_detected: bool,
}

impl fmt::Display for LineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut errors = Vec::new();
        if self.overrun {
            errors.push("overrun");
        }
        if self.parity {
            errors.push("parity");
        }
        if self.framing {
            errors.push("framing");
        }
        if self.break_detected {
            errors.push("break");
        }
        write!(f, "{}", errors.join(", "))
    }
}

/// Serial port statistics
#[derive(Debug, Clone)]
pub struct SerialStats {
    pub tx_count: u64,
    pub rx_count: u64,
    pub error_count: u64,
    pub initialized: bool,
    pub port: ComPort,
}

impl fmt::Display for SerialStats {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{:?}: TX={} RX={} ERR={} init={}",
            self.port, self.tx_count, self.rx_count, self.error_count, self.initialized
        )
    }
}

/// Quick kernel log function for debug output on COM1
pub fn klog(io: &dyn PortIo, message: &str) {
    let mut port = SerialPort::new(ComPort::COM1);
    let _ = port.init(io);
    port.write_string(io, "[KLOG] ");
    port.write_string(io, message);
    port.write_string(io, "\n");
}

// ──────────────────── Real serial backend (hosted Unix) ─────────────────────

/// Baud rates supported by [`UnixSerialIo::open_with_baud`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnixBaud {
    B9600,
    B19200,
    B38400,
    B57600,
    B115200,
}

impl UnixBaud {
    fn termios_speed(self) -> libc::speed_t {
        match self {
            Self::B9600 => libc::B9600,
            Self::B19200 => libc::B19200,
            Self::B38400 => libc::B38400,
            Self::B57600 => libc::B57600,
            Self::B115200 => libc::B115200,
        }
    }
}

/// Real [`PortIo`] backend backed by an actual serial device node
/// (e.g. `/dev/ttyS0`, `/dev/ttyUSB0`) on a hosted Unix system.
///
/// - Writes to the Data register are written to the device (real TX).
/// - Reads of the Line Status Register use `FIONREAD` to report real
///   RX-data availability; TX is always reported ready (the kernel UART
///   driver buffers).
/// - Reads of the Data register perform a nonblocking read; they return
///   0 when no byte is available (callers must check LSR first, as the
///   16550 programming model requires).
/// - All other register accesses are served from a shadow register file,
///   since termios does not expose 16550 control registers.
///
/// The device is opened `O_NONBLOCK | O_NOCTTY` and configured to raw
/// mode at the requested baud rate.
pub struct UnixSerialIo {
    file: std::fs::File,
    /// Absolute port base this device answers for (e.g. 0x3F8 for COM1).
    port_base: u16,
    /// Shadow registers for non-data ports and config state.
    shadow: std::cell::RefCell<std::collections::HashMap<u16, u8>>,
    /// Last I/O error encountered (read/write/ioctl), for diagnostics.
    last_error: std::cell::RefCell<Option<String>>,
}

impl std::fmt::Debug for UnixSerialIo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UnixSerialIo")
            .field("port_base", &self.port_base)
            .finish_non_exhaustive()
    }
}

impl UnixSerialIo {
    /// Open `path` as the I/O-port backend for `port_base` at 115200 8N1.
    pub fn open(path: &str, port_base: u16) -> std::io::Result<Self> {
        Self::open_with_baud(path, port_base, UnixBaud::B115200)
    }

    /// Open `path` and configure the termios line to `baud` raw mode.
    pub fn open_with_baud(path: &str, port_base: u16, baud: UnixBaud) -> std::io::Result<Self> {
        use std::os::unix::fs::OpenOptionsExt;
        let file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .custom_flags(libc::O_NOCTTY | libc::O_NONBLOCK)
            .open(path)?;

        // Configure termios: raw mode, requested baud, 8N1.
        let fd = std::os::unix::io::AsRawFd::as_raw_fd(&file);
        unsafe {
            let mut tio: libc::termios = std::mem::zeroed();
            if libc::tcgetattr(fd, &mut tio) != 0 {
                return Err(std::io::Error::last_os_error());
            }
            libc::cfmakeraw(&mut tio);
            libc::cfsetispeed(&mut tio, baud.termios_speed());
            libc::cfsetospeed(&mut tio, baud.termios_speed());
            tio.c_cflag &= !(libc::CSIZE | libc::PARENB | libc::CSTOPB);
            tio.c_cflag |= libc::CS8 | libc::CREAD | libc::CLOCAL;
            if libc::tcsetattr(fd, libc::TCSANOW, &tio) != 0 {
                return Err(std::io::Error::last_os_error());
            }
        }

        Ok(Self {
            file,
            port_base,
            shadow: std::cell::RefCell::new(std::collections::HashMap::new()),
            last_error: std::cell::RefCell::new(None),
        })
    }

    /// Number of bytes currently available to read (real FIONREAD).
    pub fn bytes_available(&self) -> usize {
        let fd = std::os::unix::io::AsRawFd::as_raw_fd(&self.file);
        let mut n: libc::c_int = 0;
        let rc = unsafe { libc::ioctl(fd, libc::FIONREAD, &mut n) };
        if rc == 0 && n > 0 {
            n as usize
        } else {
            0
        }
    }

    /// Last recorded I/O error, if any.
    pub fn last_error(&self) -> Option<String> {
        self.last_error.borrow().clone()
    }

    fn note_error(&self, e: &std::io::Error) {
        *self.last_error.borrow_mut() = Some(e.to_string());
    }
}

impl PortIo for UnixSerialIo {
    fn read_port(&self, port: u16) -> u8 {
        if port_base(port) != self.port_base {
            return *self.shadow.borrow().get(&port).unwrap_or(&0);
        }
        match reg_index(port) {
            x if x == UartRegister::LineStatus.offset() as usize => {
                // Real status: RX data ready iff FIONREAD > 0; TX always
                // ready because the kernel UART buffers writes.
                let mut status = lsr::TX_HOLDING_EMPTY | lsr::TX_EMPTY;
                if self.bytes_available() > 0 {
                    status |= lsr::DATA_READY;
                }
                status
            }
            x if x == UartRegister::Data.offset() as usize => {
                // Respect DLAB: divisor latch reads come from shadow.
                let lcr = *self
                    .shadow
                    .borrow()
                    .get(&(self.port_base + UartRegister::LineControl.offset()))
                    .unwrap_or(&0);
                if lcr & lcr::DLAB != 0 {
                    return *self.shadow.borrow().get(&port).unwrap_or(&0);
                }
                let mut buf = [0u8; 1];
                match std::io::Read::read(&mut &self.file, &mut buf) {
                    Ok(1) => buf[0],
                    Ok(_) => 0,
                    Err(e) => {
                        if e.kind() != std::io::ErrorKind::WouldBlock {
                            self.note_error(&e);
                        }
                        0
                    }
                }
            }
            _ => *self.shadow.borrow().get(&port).unwrap_or(&0),
        }
    }

    fn write_port(&self, port: u16, value: u8) {
        if port_base(port) != self.port_base {
            self.shadow.borrow_mut().insert(port, value);
            return;
        }
        match reg_index(port) {
            x if x == UartRegister::Data.offset() as usize => {
                // Respect DLAB: divisor writes are config, not wire data.
                let lcr = *self
                    .shadow
                    .borrow()
                    .get(&(self.port_base + UartRegister::LineControl.offset()))
                    .unwrap_or(&0);
                if lcr & lcr::DLAB != 0 {
                    self.shadow.borrow_mut().insert(port, value);
                    return;
                }
                if let Err(e) = std::io::Write::write_all(&mut &self.file, &[value]) {
                    self.note_error(&e);
                }
            }
            _ => {
                self.shadow.borrow_mut().insert(port, value);
            }
        }
    }
}

#[cfg(test)]
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_serial_config_default() {
        let config = SerialConfig::default();
        assert_eq!(config.baud_rate, BaudRate::Baud115200);
        assert_eq!(config.data_bits, DataBits::Eight);
        assert_eq!(config.stop_bits, StopBits::One);
        assert_eq!(config.parity, Parity::None);
    }

    #[test]
    fn test_com_port_addresses() {
        assert_eq!(ComPort::COM1.base_address(), 0x3F8);
        assert_eq!(ComPort::COM2.base_address(), 0x2F8);
        assert_eq!(ComPort::COM3.base_address(), 0x3E8);
        assert_eq!(ComPort::COM4.base_address(), 0x2E8);
    }

    #[test]
    fn test_register_offsets() {
        assert_eq!(UartRegister::Data.offset(), 0);
        assert_eq!(UartRegister::InterruptEnable.offset(), 1);
        assert_eq!(UartRegister::LineStatus.offset(), 5);
    }

    #[test]
    fn test_log_level_ordering() {
        assert!(LogLevel::Emergency < LogLevel::Debug);
        assert!(LogLevel::Error < LogLevel::Warning);
    }

    #[test]
    fn test_emulated_uart_init_and_transmit() {
        let mut io = Emulated16550Io::new();
        let mut port = SerialPort::new(ComPort::COM1);

        // Full init sequence incl. loopback self-test must pass against
        // the functional register model.
        port.init(&io).expect("emulated UART init");

        // After init, loopback is disabled — written bytes land in tx_log.
        port.write_string(&io, "hello\n");
        let tx = io.take_transmit_log(ComPort::COM1.base_address());
        let s = String::from_utf8_lossy(&tx);
        assert!(s.contains("hello"), "tx_log missing payload: {s:?}");
        assert!(s.contains("\r\n"), "newline should become CRLF: {s:?}");
    }

    #[test]
    fn test_emulated_uart_receive() {
        let io = Emulated16550Io::new();
        let mut port = SerialPort::new(ComPort::COM1);
        port.init(&io).expect("emulated UART init");

        // Inject inbound bytes and verify they are readable.
        let mut io = io;
        io.inject_received(ComPort::COM1.base_address(), b"ping");
        assert!(port.data_available(&io));
        assert_eq!(port.try_read_byte(&io), Some(b'p'));
        assert_eq!(port.try_read_byte(&io), Some(b'i'));
        assert_eq!(port.try_read_byte(&io), Some(b'n'));
        assert_eq!(port.try_read_byte(&io), Some(b'g'));
        assert_eq!(port.try_read_byte(&io), None);
    }

    #[test]
    fn test_unix_serial_io_missing_device_is_error() {
        // A nonexistent device node must fail honestly, not fabricate a port.
        assert!(UnixSerialIo::open("/dev/ttyS999-nope", ComPort::COM1.base_address()).is_err());
    }

    #[test]
    fn test_serial_stats_display() {
        let stats = SerialStats {
            tx_count: 100,
            rx_count: 50,
            error_count: 0,
            initialized: true,
            port: ComPort::COM1,
        };
        let s = format!("{}", stats);
        assert!(s.contains("COM1"));
        assert!(s.contains("TX=100"));
    }
}
