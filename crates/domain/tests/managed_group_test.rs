use envtools_domain::model::group_kind::GroupKind;
use envtools_domain::model::hosts_entry::HostsEntry;
use envtools_domain::model::managed_group::ManagedGroup;

#[test]
fn new_group_defaults_to_env_kind() {
    let group = ManagedGroup::new("test", "desc");
    assert_eq!(group.kind(), GroupKind::Env);
    assert!(group.hosts_entries().is_empty());
}

#[test]
fn new_hosts_group_has_hosts_kind() {
    let group = ManagedGroup::new_hosts("dns-local", "local dns");
    assert_eq!(group.kind(), GroupKind::Hosts);
    assert!(group.variables().is_empty());
}

#[test]
fn variables_and_hosts_entries_coexist_in_one_group() {
    use envtools_domain::model::env_variable::EnvVariable;

    let mut group = ManagedGroup::new("fullstack", "本地全栈");
    group
        .add_variable(EnvVariable::new("JAVA_HOME", "/usr/lib/jvm/java-17").unwrap())
        .unwrap();
    group
        .add_hosts_entry(HostsEntry::new("127.0.0.1", "api.local").unwrap())
        .unwrap();

    assert_eq!(group.variables().len(), 1);
    assert_eq!(group.hosts_entries().len(), 1);
}

#[test]
fn hosts_kind_group_accepts_variables() {
    use envtools_domain::model::env_variable::EnvVariable;

    let mut group = ManagedGroup::new_hosts("legacy", "");
    let result = group.add_variable(EnvVariable::new("KEY", "val").unwrap());

    assert!(result.is_ok());
    assert_eq!(group.variables().len(), 1);
}

#[test]
fn env_kind_group_accepts_hosts_entries() {
    let mut group = ManagedGroup::new("legacy", "");
    let result = group.add_hosts_entry(HostsEntry::new("127.0.0.1", "test.local").unwrap());

    assert!(result.is_ok());
    assert_eq!(group.hosts_entries().len(), 1);
}

#[test]
fn duplicate_copies_content_and_starts_inactive() {
    use envtools_domain::model::env_variable::EnvVariable;

    let mut source = ManagedGroup::with_priority("dev", "开发环境", 7);
    source.enable();
    source
        .add_variable(EnvVariable::new("API_URL", "http://dev.local").unwrap())
        .unwrap();
    source
        .add_hosts_entry(HostsEntry::new("127.0.0.1", "api.local").unwrap())
        .unwrap();

    let copy = source.duplicate("dev-copy");

    assert_eq!(copy.name(), "dev-copy");
    assert_eq!(copy.description(), "开发环境");
    assert_eq!(
        copy.priority(),
        envtools_domain::model::priority::Priority::new(7)
    );
    assert_eq!(copy.variables().len(), 1);
    assert_eq!(copy.hosts_entries().len(), 1);
    assert!(
        !copy.is_active(),
        "a duplicated environment must start inactive"
    );
}

#[test]
fn duplicate_emits_group_created_event() {
    use envtools_domain::event::DomainEvent;

    let source = ManagedGroup::new("dev", "");
    let mut copy = source.duplicate("dev-copy");

    let events = copy.take_events();
    assert_eq!(events.len(), 1);
    assert!(matches!(&events[0], DomainEvent::GroupCreated { name } if name == "dev-copy"));
}

#[test]
fn add_and_remove_hosts_entry() {
    let mut group = ManagedGroup::new_hosts("dns", "");
    let entry = HostsEntry::new("10.0.0.1", "api.dev").unwrap();
    group.add_hosts_entry(entry).unwrap();
    assert_eq!(group.hosts_entries().len(), 1);

    group.remove_hosts_entry("api.dev").unwrap();
    assert_eq!(group.hosts_entries().len(), 0);
}

#[test]
fn duplicate_hostname_updates_ip() {
    let mut group = ManagedGroup::new_hosts("dns", "");
    group
        .add_hosts_entry(HostsEntry::new("10.0.0.1", "api.dev").unwrap())
        .unwrap();
    group
        .add_hosts_entry(HostsEntry::new("192.168.1.1", "api.dev").unwrap())
        .unwrap();

    assert_eq!(group.hosts_entries().len(), 1);
    assert_eq!(group.hosts_entries()[0].ip(), "192.168.1.1");
}
