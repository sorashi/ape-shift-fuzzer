use bnf::{Grammar, Term};
use color_eyre::eyre::{eyre, ContextCompat};
use color_eyre::Result;
use gxhash::HashMap;
use log::warn;
use rand::seq::SliceRandom;
use std::cell::RefCell;
use std::fmt::Display;
use std::rc::Rc;
use std::str::FromStr;

pub fn get_url_grammar() -> GrammarWithMinimalTrees {
    GrammarWithMinimalTrees::new(Grammar::from_str(include_str!("./url.bnf")).unwrap()).unwrap()
}
pub fn get_arith_grammar() -> GrammarWithMinimalTrees {
    GrammarWithMinimalTrees::new(Grammar::from_str(include_str!("./arith.bnf")).unwrap()).unwrap()
}

pub struct GrammarWithMinimalTrees {
    grammar: Grammar,
    min_trees: HashMap<String, ParseTree>,
}

impl GrammarWithMinimalTrees {
    pub fn new(grammar: Grammar) -> Result<Self> {
        let min_trees = build_nonterminal_to_shortest_terminating_path(&grammar)?;
        Ok(Self { grammar, min_trees })
    }
}

impl From<Grammar> for GrammarWithMinimalTrees {
    fn from(value: Grammar) -> Self {
        GrammarWithMinimalTrees::new(value).unwrap()
    }
}

fn build_nonterminal_to_shortest_terminating_path(
    grammar: &Grammar,
) -> Result<HashMap<String, ParseTree>> {
    let nonterminals = grammar.productions_iter().count();
    let mut map: HashMap<String, ParseTree> = HashMap::default();
    let mut iters = 0;
    while map.len() < nonterminals {
        if iters > nonterminals {
            return Err(eyre!(
                "Infinite loop or non-existent production rule (invalid grammar)"
            ));
        }
        'prod: for production in grammar.productions_iter() {
            let Term::Nonterminal(lhs) = &production.lhs else {
                return Err(eyre!("Invalid lhs"));
            };
            if map.contains_key(lhs) {
                continue;
            }
            'exp: for expression in production.rhs_iter() {
                let mut result = ParseTree {
                    lhs: production.lhs.clone(),
                    rhs: vec![],
                };
                for term in expression.terms_iter() {
                    match term {
                        Term::Terminal(t) => {
                            result.rhs.push(ParseTreeNode::Terminal(t.clone()));
                        }
                        Term::Nonterminal(nt) => {
                            if let Some(s) = map.get(nt) {
                                result
                                    .rhs
                                    .push(ParseTreeNode::Nonterminal(Rc::new(RefCell::new(
                                        s.clone(),
                                    ))));
                            } else {
                                continue 'exp;
                            }
                        }
                    }
                }
                map.insert(lhs.to_string(), result);
                continue 'prod;
            }
        }
        iters += 1;
    }
    Ok(map)
}

#[derive(Debug, Clone)]
pub struct ParseTree {
    lhs: Term,
    rhs: Vec<ParseTreeNode>,
}

impl Display for ParseTree {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut result = String::new();
        for node in &self.rhs {
            match node {
                ParseTreeNode::Terminal(t) => {
                    result.push_str(t);
                }
                ParseTreeNode::Nonterminal(nt) => {
                    result.push_str(&nt.borrow().to_string());
                }
            }
        }
        write!(f, "{}", result)
    }
}

#[derive(Debug, Clone)]
pub enum ParseTreeNode {
    Terminal(String),
    Nonterminal(Rc<RefCell<ParseTree>>),
}

/// Generates a parse tree of a random sentence derived from the grammar's first rule.
/// The `stack_size` is a bounding parameter to limit the maximum size of the generated tree.
pub fn generate(
    grammar: &GrammarWithMinimalTrees,
    stack_size: usize,
) -> Result<Rc<RefCell<ParseTree>>> {
    if let Term::Nonterminal(lhs) = &grammar
        .grammar
        .productions_iter()
        .next()
        .context("No start production found")?
        .lhs
    {
        generate_from(grammar, stack_size, lhs)
    } else {
        Err(eyre!("No start production"))
    }
}

/// Generates a parse tree of a random sentence derived from the grammar's specific rule.
/// The `stack_size` is a bounding parameter to limit the maximum size of the generated tree.
pub fn generate_from(
    grammar: &GrammarWithMinimalTrees,
    stack_size: usize,
    rule: &str,
) -> Result<Rc<RefCell<ParseTree>>> {
    let map = &grammar.min_trees;
    let grammar = &grammar.grammar;
    // Custom generation is needed, because the bnf crate uses recursion which leads to stack overflow.
    // Furthermore, we need the whole syntax tree to be generated, not just the string.
    // The bnf crate parser does not work for all grammars, for longer strings it won't stop running.
    let base = grammar
        .productions_iter()
        .find(|p| {
            if let Term::Nonterminal(lhs) = &p.lhs {
                lhs == rule
            } else {
                false
            }
        })
        .context("The rule was not found")?;
    let root = Rc::new(RefCell::new(ParseTree {
        lhs: base.lhs.clone(),
        rhs: vec![],
    }));
    let mut stack = vec![root.clone()];
    let mut iters = 0;
    while let Some(current) = stack.pop() {
        if iters >= stack_size || stack.len() >= stack_size {
            warn!("Stack size exceeded, using shortcut");
            let rule = match &current.borrow().lhs {
                Term::Nonterminal(rule) => rule.to_string(),
                _ => return Err(eyre!("Invalid rule")),
            };
            current.replace(map.get(&rule).context("No shortcut found")?.clone());
            continue;
        }
        let mut current = current.borrow_mut();
        let production = grammar
            .productions_iter()
            .find(|p| p.lhs == current.lhs)
            .context("No production found")?;
        let choices = production.rhs_iter().collect::<Vec<_>>();
        let choice = choices
            .choose(&mut rand::thread_rng())
            .context("No choices found")?;
        for term in choice.terms_iter() {
            match term {
                Term::Terminal(t) => {
                    current.rhs.push(ParseTreeNode::Terminal(t.clone()));
                }
                nt @ Term::Nonterminal(_) => {
                    let child = Rc::new(RefCell::new(ParseTree {
                        lhs: nt.clone(),
                        rhs: vec![],
                    }));
                    current.rhs.push(ParseTreeNode::Nonterminal(child.clone()));
                    stack.push(child);
                }
            };
        }
        iters += 1;
    }

    Ok(root)
}

#[cfg(test)]
mod tests {
    use super::*;
    use color_eyre::Result;
    #[test]
    fn test_generate_url() -> Result<()> {
        let _ = env_logger::try_init();
        let grammar = get_url_grammar();
        let s = generate(&grammar, 1000)?;
        eprintln!("{}", s.borrow());
        assert!(!s.borrow().to_string().is_empty());
        Ok(())
    }

    #[test]
    fn test_generate_arith() -> Result<()> {
        let _ = env_logger::try_init();
        let grammar = get_arith_grammar();
        let s = generate(&grammar, 1000)?;
        eprintln!("{}", s.borrow());
        assert!(!s.borrow().to_string().is_empty());
        Ok(())
    }

    #[test]
    fn test_nonterminals_to_shortest_terminating_path() -> Result<()> {
        let _ = env_logger::try_init();
        let grammar = Grammar::from_str(include_str!("./arith.bnf"))?;
        let map = build_nonterminal_to_shortest_terminating_path(&grammar)?
            .into_iter()
            .map(|(k, v)| (k, v.to_string()))
            .collect::<HashMap<String, String>>();
        let expected = [
            ("assignment_lhs", "a="),
            ("unary_op", "-"),
            ("binary_op", "+"),
            ("whitespace", " "),
            ("identifier", "a"),
            ("expr", "0"),
            ("assignment", "a=0"),
            ("arith", "0"),
            ("root", "0"),
            ("digit", "0"),
            ("number", "0"),
            ("lower_alpha", "a"),
            ("upper_alpha", "A"),
            ("function", "a(0)"),
        ]
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect::<HashMap<String, String>>();
        assert_eq!(map, expected);
        Ok(())
    }
}
