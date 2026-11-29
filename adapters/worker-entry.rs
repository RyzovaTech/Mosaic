
// Runtime executable entry, compiled inside the native engine's original workspace.
#[path = "adapter_contract/bridge.rs"]
mod bridge;
#[path = "adapter_contract/runtime.rs"]
mod runtime;
use adapter_contract as adapter;
fn main(){
    WORKER_FIXTURE_HOOK
    let session=std::env::args().nth(1).and_then(|v|v.parse::<u64>().ok()).filter(|n|*n!=0).unwrap_or_else(||{eprintln!("invalid worker incarnation");std::process::exit(2)});
    let native=ENGINE_ADAPTER::new().unwrap_or_else(|e|{eprintln!("native adapter initialization failed: {e:?}");std::process::exit(1)});
    if let Err(e)=runtime::serve(Box::new(native),session,std::io::stdin().lock(),std::io::stdout().lock()){
        eprintln!("worker transport failed: {e:?}");std::process::exit(1);
    }
}
