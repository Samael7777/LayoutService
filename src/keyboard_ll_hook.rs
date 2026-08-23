use std::os::windows::io::AsRawHandle;
use std::sync::{mpsc, Arc, LazyLock, Mutex};
use std::thread;
use std::thread::{JoinHandle};
use windows::Win32::Foundation::{HANDLE, HINSTANCE, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{SetWindowsHookExW, HHOOK, WH_KEYBOARD_LL, CallNextHookEx, KBDLLHOOKSTRUCT, LLKHF_UP, MSG, GetMessageW, TranslateMessage, DispatchMessageW, PostThreadMessageW, WM_QUIT};
use windows::Win32::System::Threading::GetThreadId;
use windows_core::Free;
use crate::external_tools::get_last_error_formatted::get_last_error_formatted;
use crate::thread_state::{CurrentState, ThreadState};

static HOOK: LazyLock<Arc<Mutex<KeyboardLLHook>>> = LazyLock::new(||{Arc::new(Mutex::new(KeyboardLLHook::default()))});
static CURRENT_COMBO: LazyLock<Arc<Mutex<Vec<u32>>>> = LazyLock::new(||{Arc::new(Mutex::new(Vec::new()))});


pub type KeyboardHookHandler = Arc<dyn Fn(&[u32]) + Send + Sync>;

enum HookMessage {
    ComboPressed(Vec<u32>),
    Quit,
}

#[derive(Default)]
pub struct KeyboardLLHook {
    rx_channel: Option<mpsc::Receiver<HookMessage>>,
    tx_channel: Option<mpsc::Sender<HookMessage>>,
    handler: Option<KeyboardHookHandler>,
    hook_thread: Option<JoinHandle<()>>,
    event_thread: Option<JoinHandle<()>>,
    hook_thread_state: Arc<ThreadState<String>>,
}

impl KeyboardLLHook {
    pub fn start(handler: KeyboardHookHandler) -> Result<(), String> {
        init_hook_struct(handler)?;
        let hook_thread = thread::spawn(move || { hook_thread() });

        {
            let hook_thread_state = HOOK.lock().unwrap().hook_thread_state.clone();
            hook_thread_state.wait_init();

            let hook_current_state = hook_thread_state.state.lock().unwrap().clone();
            if let CurrentState::Failed(err) = hook_current_state {
                HOOK.lock().unwrap().handler = None;
                return Err(err);
            };
        }

        let event_thread = thread::spawn(move || { event_thread() });

        let mut hook_guard = HOOK.lock().unwrap();
        hook_guard.hook_thread = Some(hook_thread);
        hook_guard.event_thread = Some(event_thread);

        Ok(())
    }

    pub fn stop() -> Result<(), String> {
        CURRENT_COMBO.lock().unwrap().clear();


        let thread_id = {
            let guard = HOOK.lock().unwrap();
            let Some(thread) = guard.hook_thread.as_ref() else {
                return Err("Hook already stopped.".to_string());
            };
            let thread_handle = thread.as_raw_handle();
            unsafe { GetThreadId(HANDLE(thread_handle)) }
        };

        close_thread_message(thread_id)?;

        let hook_thread = HOOK.lock().unwrap().hook_thread.take().unwrap();
        hook_thread.join().expect("Failed to join hook thread");

        let (tx, event_thread) = {
            let mut guard = HOOK.lock().unwrap();
            (guard.tx_channel.clone().unwrap(), guard.event_thread.take().unwrap())
        };
        tx.send(HookMessage::Quit).unwrap();
        event_thread.join().expect("Failed to join event thread");

        Ok(())
    }
}

unsafe extern "system" fn hook_proc(code: i32, w_param: WPARAM, l_param: LPARAM) -> LRESULT {
    unsafe {
        if code < 0 {
            return CallNextHookEx(None, code, w_param, l_param);
        }

        if !hook_handler(l_param) {
            return LRESULT(1);
        }

        CallNextHookEx(None, code, w_param, l_param)
    }
}

fn hook_thread() {

    let hook_guard = HOOK.lock().unwrap();

    let mut hook_handler = match init_hook() {
        Ok(hook) => hook,
        Err(err) => {
            hook_guard.hook_thread_state.set_state(CurrentState::Failed(err));
            return;
        }
    };

    let thread_state = hook_guard.hook_thread_state.clone();
    drop(hook_guard);

    thread_state.set_state(CurrentState::Running);

    let mut msg = MSG::default();
    unsafe {
        while GetMessageW(&mut msg, None, 0, 0).into() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        hook_handler.free()
    }

    thread_state.set_state(CurrentState::Stopped);
}

fn event_thread() {
    let (combo_handler, rx) = {
        let mut hook_guard = HOOK.lock().unwrap();
        let Some(combo_handler) = hook_guard.handler.clone() else {
            return;
        };
        let Some(rx) = hook_guard.rx_channel.take() else {
            return;
        };
        (combo_handler, rx)
    };

    loop {
        match rx.recv() {
            Ok(HookMessage::Quit) => return,
            Ok(HookMessage::ComboPressed(combo)) => combo_handler(&combo),
            Err(_) => return,
        }
    }
}

fn hook_handler (l_param: LPARAM) -> bool {
    let tx = HOOK.lock().unwrap().tx_channel.clone().unwrap();

    let ki = unsafe { &*(l_param.0 as *const KBDLLHOOKSTRUCT) };
    let key = ki.vkCode;
    let is_up = ki.flags.contains(LLKHF_UP);
    let mut current_combo = CURRENT_COMBO.lock().unwrap();

    if is_up {
        if current_combo.len() > 0 {
            let combo = current_combo.clone();
            tx.send(HookMessage::ComboPressed(combo)).unwrap();
        }
        current_combo.retain(|&x| x != key);
    } else {
        if !current_combo.contains(&key) {
            current_combo.push(key);
        }
    }

    true
}

fn init_hook_struct(handler: KeyboardHookHandler) -> Result<(), String> {
    let mut guard = HOOK.lock().unwrap();
    if guard.hook_thread.is_some() {
        return Err("Hook already running".to_string());
    }

    let (tx, rx) = mpsc::channel::<HookMessage>();
    guard.tx_channel = Some(tx);
    guard.rx_channel = Some(rx);
    guard.handler = Some(handler);
    guard.hook_thread_state.set_state(CurrentState::Initializing);

    Ok(())
}

fn init_hook() -> Result<HHOOK, String>{
    unsafe {
        let hinstance = GetModuleHandleW(None)
            .map_err(|_| get_last_error_formatted())?;

        let hook = SetWindowsHookExW(
            WH_KEYBOARD_LL,
            Some(hook_proc),
            Some(HINSTANCE(hinstance.0)),
            0,
        ).map_err(|_| get_last_error_formatted())?;

        Ok(hook)
    }
}

fn close_thread_message(thread_id: u32) -> Result<(), String> {
    unsafe{
        PostThreadMessageW(thread_id, WM_QUIT, WPARAM(0),LPARAM(0))
            .map_err(|_| get_last_error_formatted())?;
    }

    Ok(())
}