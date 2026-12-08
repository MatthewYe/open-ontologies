// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

//! `sh:sparql` pre-binding is visible in nested groups, `BIND` and triple
//! patterns, and `$shapesGraph`/`$currentShape` resolve to the shapes graph.
//!
//! The old implementation used spareval's `substitute_variable`, which only
//! reaches the projection, so `pre-binding-003/004/005` answered `conforms:
//! true` and `shapesGraph-001` could not see `$shapesGraph` at all.

use std::sync::Arc;

use open_ontologies::graph::GraphStore;
use open_ontologies::shacl::ShaclValidator;

fn validate(tag: &str, data: &str, shapes: &str) -> serde_json::Value {
    let dir = std::env::temp_dir().join(format!(
        "oo-shacl-prebinding-{}-{tag}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let data_path = dir.join("data.ttl");
    std::fs::write(&data_path, data).unwrap();

    let store = Arc::new(GraphStore::new());
    store
        .load_file(data_path.to_str().expect("temp path is UTF-8"))
        .expect("load the data");
    let report = ShaclValidator::validate(&store, shapes).expect("validate");
    serde_json::from_str(&report).expect("the report is JSON")
}

const DATA: &str = r#"
@prefix ex: <http://ex.org/> .
ex:InvalidResource ex:property "Label" .
"#;

/// `pre-binding-003`: `$this` is bound inside nested groups and filters.
#[test]
fn prebinding_reaches_nested_groups() {
    let shapes = r#"
@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix ex: <http://ex.org/> .
ex:TestShape a sh:NodeShape ;
  sh:targetNode ex:InvalidResource ;
  sh:sparql [
    sh:message "nested group" ;
    sh:select """
      SELECT $this
      WHERE {
        { { FILTER ($this = <http://ex.org/InvalidResource>) } FILTER bound($this) }
        FILTER (true)
      }""" ;
  ] .
"#;
    let report = validate("nested", DATA, shapes);
    assert_eq!(report["conforms"], false, "{report}");
    assert_eq!(report["violations"].as_array().map(Vec::len), Some(1));
    assert_eq!(
        report["violations"][0]["focus_node"],
        "http://ex.org/InvalidResource"
    );
}

/// `pre-binding-004`: `BIND` sees the initial `$this` binding.
#[test]
fn prebinding_reaches_bind() {
    let shapes = r#"
@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix ex: <http://ex.org/> .
ex:TestShape a sh:NodeShape ;
  sh:targetNode ex:InvalidResource ;
  sh:sparql [
    sh:message "bind" ;
    sh:select """
      SELECT $this
      WHERE {
        BIND ($this AS ?that) .
        FILTER (?that = <http://ex.org/InvalidResource>)
      }""" ;
  ] .
"#;
    let report = validate("bind", DATA, shapes);
    assert_eq!(report["conforms"], false, "{report}");
    assert_eq!(report["violations"].as_array().map(Vec::len), Some(1));
}

/// `pre-binding-005`: `$this` is bound in a triple pattern.
#[test]
fn prebinding_reaches_triple_patterns() {
    let shapes = r#"
@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix ex: <http://ex.org/> .
ex:TestShape a sh:NodeShape ;
  sh:targetNode ex:InvalidResource ;
  sh:sparql [
    sh:message "triple" ;
    sh:select """
      SELECT $this
      WHERE {
        { FILTER bound($this) }
        $this <http://ex.org/property> "Label" .
        FILTER bound($this)
      }""" ;
  ] .
"#;
    let report = validate("triple", DATA, shapes);
    assert_eq!(report["conforms"], false, "{report}");
    assert_eq!(report["violations"].as_array().map(Vec::len), Some(1));
}

/// `shapesGraph-001`: `$shapesGraph` names a graph that contains the shapes,
/// and `$currentShape` is the shape being evaluated.
#[test]
fn prebinding_exposes_the_shapes_graph() {
    let shapes = r#"
@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix ex: <http://ex.org/> .
ex:TestShape a sh:NodeShape ;
  sh:targetNode ex:InvalidResource ;
  ex:property 42 ;
  sh:sparql [
    sh:message "shapes graph" ;
    sh:select """
      SELECT $this
      WHERE {
        FILTER bound($shapesGraph) .
        GRAPH $shapesGraph {
          FILTER bound($currentShape) .
          $currentShape <http://ex.org/property> 42
        }
      }""" ;
  ] .
"#;
    let report = validate("shapes-graph", DATA, shapes);
    assert_eq!(report["conforms"], false, "{report}");
    assert_eq!(report["violations"].as_array().map(Vec::len), Some(1));
}
